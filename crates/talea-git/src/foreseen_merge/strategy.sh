#!/bin/sh
# Scrive un'unione già calcolata da Talea. Lo avvia `git merge`, come strategia.
#
# Non deve mai uscire con un codice maggiore di 1: vorrebbe dire "non so farlo", e git tornerebbe indietro da solo,
# cancellando ciò che non conosce.

# Un altro programma, come un editor, può tenere occupato lo stage per un attimo.
stage() {
	tries=0
	until git update-index -z --index-info <"$1"; do
		tries=$((tries + 1))
		[ "$tries" -lt 5 ] || return 1
		sleep 1
	done
}

while IFS= read -r line; do
	printf '%s\n' "$line"
done <"$TALEA_MERGE/messages"

# Da quando Talea ha guardato può esserci finito qualcosa, che entrerebbe nel commit.
if ! git diff-index --cached --quiet HEAD --; then
	echo 'error: the staged changes would be overwritten by merge' >&2
	exit 1
fi

if ! said=$(git read-tree -m -u HEAD "$TALEA_TREE" 2>&1); then
	printf '%s\n' "$said" >&2
	case $said in
	*'Cannot merge.'* | *' by merge.'* | *' would lose untracked files in '*)
		# Si è rifiutato: non ha toccato nulla.
		;;
	*)
		# Finché nello stage questi file hanno due versioni, nessuno può concludere per sbaglio un'unione a metà.
		stage "$TALEA_MERGE/unfinished"
		;;
	esac
	exit 1
fi

if [ -s "$TALEA_MERGE/conflicts" ]; then
	stage "$TALEA_MERGE/conflicts" || exit 1
	# Anche git ricorda che cosa ha scritto, per riconoscerlo dopo.
	git update-ref AUTO_MERGE "$TALEA_TREE"
	: >"$TALEA_MERGE/applied"
	exit 1
fi
: >"$TALEA_MERGE/applied"
