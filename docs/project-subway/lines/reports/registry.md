# Reports — Registry

Ibrido: blocco compatto per ogni segnalazione + page opzionale in `pages/`
per i casi sostanziosi.

Schema del blocco compatto (uno per `### YYYY-MM-DD — Titolo`):

```
### YYYY-MM-DD — Titolo breve

- **area**: frontend | backend | infra | data | docs | process | other
- **tag**: tag1, tag2
- **stato**: aperta | in-corso | risolta | non-risolvibile | duplicata
- **segnalata da**: utente o ruolo (opzionale)
- **sintomo**: 1–2 righe verbatim se possibile
- **esito**: 1–2 righe
- **rif**: link a commit / PR / issue / page in `pages/<slug>.md`
```

Quando un caso diventa complesso (>3 righe di esito, multi-step, interchange
multipli), aggiungere `--page` per generare `pages/YYYY-MM-DD-<slug>.md` e
linkarla dal blocco compatto.

Per chiudere un report: aggiornare `stato`, aggiungere riga `esito` definitiva,
e accodare in `log.md`:

```
## [YYYY-MM-DD] reports/transition | <titolo> — <vecchio stato> → <nuovo stato>
```

---

## Aperte

<!--
### 2026-05-20 — Microfono utente Y muto in chiamata
- **area**: backend
- **tag**: voip, audio
- **stato**: aperta
- **segnalata da**: helpdesk
- **sintomo**: utente Y non si sente in chiamate uscenti dopo update VPN
- **esito**: in indagine
- **rif**: #1234
-->

## In corso

## Risolte

## Non risolvibili / duplicate
