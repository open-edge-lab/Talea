import type { CloningMessages } from './messages';

export const cloningIt: CloningMessages = {
  button: 'Clona un repository…',
  title: 'Clona un repository',
  danger: (version) =>
    `Git ${version} ha falle note proprio nel clone. Aggiornalo, oppure clona solo da server di cui ti fidi.`,
  address: 'Indirizzo',
  parent: 'Dentro la cartella',
  parentExample: 'Percorso completo di una cartella che c’è già',
  choose: 'Scegli…',
  name: 'Con il nome',
  place: (folder) => `Finirà in ${folder}`,
  yes: 'Clona',
  no: 'Non ora',
  interrupt: 'Interrompi',
  connecting: 'Mi collego…',
  progress: {
    preparing: 'Chiedo al server che cosa contiene',
    moving: 'Scarico',
    assembling: 'Ricompongo ciò che è arrivato',
    writing_files: 'Scrivo i file',
    joining: 'Unisco',
  },
  interrupted: 'Interrotto: sul disco non è rimasto nulla.',
  busy: 'C’è già un clone in corso: aspetta che finisca.',
  missing: {
    title: (name) => `${name} c’è, ma mancano dei file`,
    interrupted: 'La storia è arrivata tutta. Ti sei fermato mentre venivano scritti i file.',
    refused: 'La storia è arrivata tutta, ma alcuni file non si sono potuti scrivere:',
    hint: 'Nel repository sembrano eliminati. Per scriverli, scarta quelle modifiche.',
    open: 'Apri il repository',
  },
};
