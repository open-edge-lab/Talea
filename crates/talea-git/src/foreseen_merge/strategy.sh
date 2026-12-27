#!/bin/sh
# Scrive un'unione già calcolata da Talea. Lo avvia `git merge`, come strategia.
#
# Se una strategia dice di non farcela, git torna indietro da solo e cancella ciò che non conosce. Per farlo gli serve la
# prenotazione dello stage: qui la si prende prima di toccare qualcosa, e chi rinuncia la lascia dov'è. Git allora si ferma
# lì, senza cancellare nulla e senza credere che ci sia un'unione da concludere. A toglierla pensa Talea.

lock=$TALEA_INDEX.lock

give_up() {
	echo "$TALEA_GIVEN_UP" >"$lock"
	echo "$TALEA_GIVEN_UP" >&2
	exit 2
}

# Un altro programma, come un editor, può averla per un attimo. Finché non è nostra non si avviano altri programmi: se uno
# non partisse, come a volte succede su Windows, git tornerebbe indietro.
tries=0
set -C
until { true >"$lock"; } 2>/dev/null; do
	tries=$((tries + 1))
	if [ "$tries" -ge 10 ]; then
		echo "fatal: Unable to create '$lock': File exists." >&2
		# L'altro la può lasciare proprio adesso: con un codice maggiore di 1 git tornerebbe indietro.
		exit 1
	fi
	sleep 1
done
set +C
true >"$TALEA_MERGE/locked"
# Resta se il computer si è spento proprio qui, e nessun altro può usarla.
rm -f "$lock.lock"

if [ "$(git rev-parse --verify --quiet HEAD)" != "$TALEA_HEAD" ]; then
	echo "$TALEA_MOVED" >&2
	give_up
fi
# Ciò che è finito in stage da quando Talea ha guardato entrerebbe nel commit.
if ! git diff-index --cached --quiet "$TALEA_HEAD" --; then
	echo 'error: the staged changes would be overwritten by merge' >&2
	give_up
fi

# Lo stage nuovo si prepara dentro la prenotazione e prende il posto dell'altro in un colpo solo, conflitti compresi:
# nessuno lo vede mai a metà. La copia conserva la data, da cui git capisce quali file rileggere.
[ ! -e "$TALEA_INDEX" ] || cp -p "$TALEA_INDEX" "$lock" || give_up
GIT_INDEX_FILE=$lock
export GIT_INDEX_FILE
# Senza file registrati può mancare anche lo stage.
[ -e "$TALEA_INDEX" ] || git read-tree --empty || give_up
git read-tree -m -u "$TALEA_HEAD" "$TALEA_TREE" || give_up
if [ -s "$TALEA_MERGE/conflicts" ]; then
	# Uno sparse checkout tiene fuori dal disco anche i file da risolvere.
	if [ -s "$TALEA_MERGE/outside" ]; then
		git checkout-index --quiet --ignore-skip-worktree-bits -z --stdin <"$TALEA_MERGE/outside"
	fi
	git update-index -z --index-info <"$TALEA_MERGE/conflicts" || give_up
fi
unset GIT_INDEX_FILE
tries=0
until mv -f "$lock" "$TALEA_INDEX"; do
	tries=$((tries + 1))
	[ "$tries" -lt 5 ] || give_up
	sleep 1
done
true >"$TALEA_MERGE/applied"

while IFS= read -r line; do
	printf '%s\n' "$line"
done <"$TALEA_MERGE/messages"
if [ -e "$TALEA_MERGE/clean" ]; then
	exit 0
fi
# Anche git ricorda che cosa ha scritto, per riconoscerlo dopo.
git update-ref AUTO_MERGE "$TALEA_TREE"
exit 1
