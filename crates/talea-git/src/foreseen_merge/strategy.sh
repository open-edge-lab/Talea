#!/bin/sh
# Scrive un'unione già calcolata da Talea. Lo avvia `git merge`, come strategia.
#
# Se una strategia dice di non farcela, git torna indietro da solo e cancella ciò che non conosce. Per farlo gli serve la
# prenotazione dello stage: qui la si prende prima di toccare qualcosa, e chi rinuncia la lascia dov'è. Git allora si ferma
# lì, senza cancellare nulla e senza credere che ci sia un'unione da concludere. A toglierla pensa Talea.
#
# Intanto Talea può chiudersi, e qualcuno può fermare questo programma: comunque vada si finisce da `end`.

lock=$TALEA_INDEX.lock
# `waiting` per la prenotazione, `holding` quando c'è, `written` alla fine.
state=waiting
answer=0

say() {
	{ echo "$$" >"$TALEA_MERGE/$1"; } 2>/dev/null
}

end() {
	case $state in
	waiting)
		# Con un codice maggiore di 1 git tornerebbe indietro, e adesso ci riuscirebbe.
		answer=1
		;;
	holding)
		echo "$TALEA_GIVEN_UP" >"$lock"
		echo "$TALEA_GIVEN_UP" >&2
		answer=2
		;;
	esac
	say ended
	exit "$answer"
}

without_hooks() {
	git -c "core.hooksPath=$TALEA_NOWHERE" "$@"
}

# Se Talea si è chiusa nessuno legge ciò che si scrive qui, e il sistema fermerebbe chi scrive. Su Windows git crede
# riuscito un programma fermato così.
trap '' PIPE
trap 'exit 2' HUP INT TERM
trap end EXIT
# Se nessuno aspetta più quest'unione, la cartella con il risultato non c'è.
say started || exit 2

# Un altro programma, come un editor, può averla per un attimo. Finché non è nostra non si avviano altri programmi: se uno
# non partisse, come a volte succede su Windows, git tornerebbe indietro.
tries=0
set -C
until { true >"$lock"; } 2>/dev/null; do
	tries=$((tries + 1))
	if [ "$tries" -ge 10 ]; then
		echo "fatal: Unable to create '$lock': File exists." >&2
		exit 2
	fi
	sleep 1
done
state=holding
set +C
say locked || exit 2
# Resta se il computer si è spento proprio qui, e nessun altro può usarla.
rm -f "$lock.lock"

if [ "$(git rev-parse --verify --quiet HEAD)" != "$TALEA_HEAD" ]; then
	echo "$TALEA_MOVED" >&2
	exit 2
fi
# Ciò che è finito in stage da quando Talea ha guardato entrerebbe nel commit.
if ! git diff-index --cached --quiet "$TALEA_HEAD" --; then
	echo 'error: the staged changes would be overwritten by merge' >&2
	exit 2
fi

# Lo stage nuovo si prepara dentro la prenotazione e prende il posto dell'altro in un colpo solo, conflitti compresi:
# nessuno lo vede mai a metà, nemmeno gli hook. La copia conserva la data, da cui git capisce quali file rileggere.
[ ! -e "$TALEA_INDEX" ] || cp -p "$TALEA_INDEX" "$lock" || exit 2
GIT_INDEX_FILE=$lock
export GIT_INDEX_FILE
# Senza file registrati può mancare anche lo stage.
[ -e "$TALEA_INDEX" ] || without_hooks read-tree --empty || exit 2
without_hooks read-tree -m -u "$TALEA_HEAD" "$TALEA_TREE" || exit 2
case $TALEA_CONFLICTS in
none) ;;
some)
	# Uno sparse checkout tiene fuori dal disco anche i file da risolvere.
	if [ -s "$TALEA_MERGE/outside" ]; then
		without_hooks checkout-index --quiet --ignore-skip-worktree-bits -z --stdin <"$TALEA_MERGE/outside"
	fi
	without_hooks update-index -z --index-info <"$TALEA_MERGE/conflicts" || exit 2
	# Anche git ricorda che cosa ha scritto, per riconoscerlo dopo.
	git update-ref AUTO_MERGE "$TALEA_TREE"
	answer=1
	;;
*)
	# Nel dubbio, un file con i segni di un conflitto non deve finire in un commit.
	exit 2
	;;
esac
unset GIT_INDEX_FILE
{
	while IFS= read -r line; do
		printf '%s\n' "$line"
	done <"$TALEA_MERGE/messages"
} 2>/dev/null

# Da qui in poi non ci si ferma più.
trap '' HUP INT TERM
tries=0
until mv -f "$lock" "$TALEA_INDEX"; do
	tries=$((tries + 1))
	[ "$tries" -lt 5 ] || exit 2
	sleep 1
done
state=written
say applied
exit
