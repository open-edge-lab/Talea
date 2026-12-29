//! Gli account che il banco consegna a git, e che cosa ne ha detto il server.

use talea_core::{QuestionAbout, QuestionAnswer, ServerAddress};
use talea_git::{AccountPlace, AccountVerdict, KeptAccount};

use super::QuestionDesk;
use crate::network::accounts::Account;

/// Account consegnato a git durante questo comando.
#[derive(Debug, Clone)]
pub(super) struct UsedAccount {
    place: AccountPlace,
    /// Il nome che voleva git, se ne aveva già uno.
    asked: Option<String>,
    account: Account,
    source: Source,
    /// Vero se git si è rivolto solo a Talea, e gli altri portachiavi non ne sanno nulla.
    is_alone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    /// L'ha scritto l'utente, e vuole che lo si ricordi.
    Written,
    /// L'ha scritto l'utente, ma solo per questa volta.
    WrittenOnce,
    /// È quello di un servizio: ha già il suo posto, e dura poco.
    Connected,
    /// Lo conosceva già un altro portachiavi.
    Kept(KeptAccount),
}

impl QuestionDesk {
    /// Account per git. Niente se l'utente non vuole darlo. `alone_at` c'è dove git si rivolge solo a questo banco: è
    /// il posto del server fra quelli con un account collegato.
    pub async fn account(
        &self,
        place: AccountPlace,
        user: Option<String>,
        alone_at: Option<usize>,
    ) -> Option<Account> {
        if self.is_silent && place.is_exposed() {
            // Da sola Talea non manda una password in chiaro: ci si può essere arrivati anche da un altro indirizzo.
            return None;
        }
        let _turn = self.turn.lock().await;
        // Durante un comando può chiederlo più di un programma. Se però git lo consegnerebbe anche ad altri, uno dato
        // solo a Talea non va bene.
        let is_alone = alone_at.is_some();
        let given = self.last_used(&place, user.as_deref());
        if let Some(given) = given.filter(|given| given.is_alone == is_alone) {
            return Some(given.account);
        }
        let server = alone_at.and_then(|number| self.connected.get(number));
        let server = server.filter(|server| place.is_at(server));
        let (account, source) = match self.known(&place, user.as_deref(), server).await {
            Some(known) => known,
            None => self.ask_account(&place, user.clone()).await?,
        };
        self.state().used.push(UsedAccount {
            place,
            asked: user,
            account: account.clone(),
            source,
            is_alone,
        });
        Some(account)
    }

    /// Un account che si conosce senza disturbare l'utente. Quello collegato solo per il suo server, e solo dove git
    /// non lo consegnerebbe anche ad altri.
    async fn known(
        &self,
        place: &AccountPlace,
        user: Option<&str>,
        server: Option<&ServerAddress>,
    ) -> Option<(Account, Source)> {
        if let Some(server) = server
            && let Some(kept) = self.kept(place, user, server).await
        {
            let account = Account {
                user: kept.user.clone(),
                password: kept.password.clone(),
            };
            return Some((account, Source::Kept(kept)));
        }
        let written = self.accounts.known.of(place);
        if let Some(account) = written.filter(|account| account.is_of(user)) {
            return Some((account, Source::Written));
        }
        let account = self.accounts.connected.for_git(server?, user).await?;
        Some((account, Source::Connected))
    }

    /// Chi conosce già una password per quel server risponde prima dell'account collegato.
    async fn kept(
        &self,
        place: &AccountPlace,
        user: Option<&str>,
        server: &ServerAddress,
    ) -> Option<KeptAccount> {
        let others = self.others.as_ref()?;
        let known = &self.accounts.known;
        if !self.keychains.include(place) || known.is_unknown_to_keychains(place, user) {
            return None;
        }
        tracing::debug!(server = server.host(), "asking the keychains of the user");
        others.find(place, user).await
    }

    fn last_used(&self, place: &AccountPlace, user: Option<&str>) -> Option<UsedAccount> {
        let state = self.state();
        let is_same = |used: &&UsedAccount| used.place == *place && used.account.is_of(user);
        state.used.iter().rfind(is_same).cloned()
    }

    /// Il server lo ha riconosciuto. Di solito, se c'è un portachiavi, lo sta già conservando git. Dove si è rivolto
    /// solo a questo banco tocca a Talea.
    pub async fn accepted(&self, place: &AccountPlace, user: Option<&str>) {
        let Some(given) = self.last_used(place, user) else {
            return;
        };
        let known = &self.accounts.known;
        match given.source {
            Source::Connected => {
                known.is_no_use_asking_keychains(place, given.asked.as_deref());
            }
            Source::Kept(account) => self.tell_others(&account, AccountVerdict::Accepted).await,
            Source::Written if !self.keychains.include(place) => {
                known.remember(given.place, given.account);
            }
            Source::Written if given.is_alone => {
                let Account { user, password } = &given.account;
                if let Some(account) = KeptAccount::written(place, user, password) {
                    self.tell_others(&account, AccountVerdict::Accepted).await;
                    // Da ora lo sanno.
                    known.ask_keychains_again(place);
                }
            }
            Source::Written | Source::WrittenOnce => {}
        }
    }

    /// Il server non lo ha voluto.
    pub async fn refused(&self, place: &AccountPlace, user: Option<&str>) {
        let is_wrong = |used: &mut UsedAccount| used.place == *place && used.account.is_of(user);
        let wrong: Vec<_> = self.state().used.extract_if(.., is_wrong).collect();
        for used in wrong {
            let known = &self.accounts.known;
            known.forget(&used.place, &used.account);
            known.ask_keychains_again(&used.place);
            match used.source {
                Source::Connected => {
                    let token = &used.account.password;
                    self.accounts.connected.is_no_longer_accepted(token);
                }
                Source::Kept(account) => {
                    self.tell_others(&account, AccountVerdict::Refused).await;
                }
                Source::Written | Source::WrittenOnce => {}
            }
        }
    }

    async fn tell_others(&self, account: &KeptAccount, verdict: AccountVerdict) {
        if let Some(others) = &self.others {
            others.tell(account, verdict).await;
        }
    }

    /// L'account scritto dall'utente non bastava: la prossima volta si chiede di nuovo. Uno che il server non riconosce
    /// lo ha già detto git; se invece manca il permesso, chi lo conserva non ha colpa.
    pub fn forget_written(&self) {
        let is_written =
            |used: &mut UsedAccount| matches!(used.source, Source::Written | Source::WrittenOnce);
        for used in self.state().used.extract_if(.., is_written) {
            self.accounts.known.forget(&used.place, &used.account);
        }
    }

    /// Vero se git può conservare un account da qualche parte.
    pub fn has_keychains(&self) -> bool {
        self.keychains.are_there()
    }

    /// Account da non conservare. Git può averli già messi in un portachiavi, se ce n'è uno e si è rivolto anche a lui.
    pub fn unwanted(&self) -> Vec<KeptAccount> {
        let state = self.state();
        let used = state.used.iter();
        let once = used.filter(|used| used.source == Source::WrittenOnce && !used.is_alone);
        let unwanted = once.filter_map(|UsedAccount { place, account, .. }| {
            KeptAccount::written(place, &account.user, &account.password)
        });
        unwanted.collect()
    }

    async fn ask_account(
        &self,
        place: &AccountPlace,
        user: Option<String>,
    ) -> Option<(Account, Source)> {
        let about = QuestionAbout::Account {
            server: place.server(),
            user: user.clone(),
            can_be_kept: self.keychains.include(place),
            is_exposed: place.is_exposed(),
        };
        let QuestionAnswer::Account {
            user: written,
            password,
            is_kept,
        } = self.show(about).await?
        else {
            return None;
        };
        let user = user.unwrap_or(written);
        let source = if is_kept {
            Source::Written
        } else {
            Source::WrittenOnce
        };
        Some((Account { user, password }, source))
    }
}
