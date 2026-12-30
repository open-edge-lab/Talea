// Chi scrive la guida, e che cosa riceve. Si decide prima: il codice esce dal PC, e il servizio si paga.
'use strict';

(() => {
  const { element, ask, field } = Prototype;
  const { request, rules } = Prototype.guided;

  const CHOICES = {
    claude: { name: 'Claude', detail: 'con una chiave creata su platform.claude.com', to: 'Anthropic', cost: 'costano 0,70 $' },
    openrouter: { name: 'OpenRouter', detail: 'un accesso solo per i modelli di tante aziende', to: 'OpenRouter', note: 'OpenRouter lo passa a chi offre il modello, solo se non conserva ciò che riceve.', cost: 'costano 0,74 $ con il modello scelto' },
    compatible: { name: 'OpenAI o un servizio compatibile', detail: 'con una chiave, e l’indirizzo se è un altro', to: 'il servizio che hai scelto', cost: 'il prezzo dipende dal servizio' },
    local: { name: 'Un modello su questo PC', detail: 'per esempio con Ollama: il codice non esce', to: null, cost: 'non costano nulla, ma ci vuole di più e la guida è meno precisa' },
    assistant: { name: 'Il tuo assistente', detail: 'per esempio Claude Code, con l’abbonamento che hai già', to: 'il tuo assistente', cost: 'rientrano nel tuo abbonamento' },
  };
  const MODELS = [
    ['Claude Opus 5.6', 'Claude Opus 5.6: capisce meglio le modifiche grosse'],
    ['Claude Sonnet 5.6', 'Claude Sonnet 5.6: costa la metà'],
    ['Claude Haiku 5.5', 'Claude Haiku 5.5: rapido, per le modifiche piccole'],
  ];

  const ROUTED = [
    ['anthropic/claude-opus-5.6', 'anthropic/claude-opus-5.6'],
    ['openai/gpt-5.4', 'openai/gpt-5.4'],
    ['qwen/qwen3-coder', 'qwen/qwen3-coder'],
  ];

  /** Con che cosa si è collegati: `null` finché l'utente non sceglie. */
  let connected = null;
  let isAlwaysAllowed = false;

  const select = (label, name, options) =>
    element('label', { class: 'field' }, label, element('select', { name }, ...options.map(([value, text]) => element('option', { value }, text))));

  /** Ogni scelta mostra solo i campi che le servono. */
  function askWho(onDone) {
    const kept = () => element('p', { class: 'hint' }, 'La chiave resta nel portachiavi del PC, e va solo a quel servizio.');
    const fields = {
      claude: [field('Chiave', { name: 'claude-key', type: 'password', placeholder: 'sk-ant-…' }), select('Modello', 'claude-model', MODELS), kept()],
      openrouter: [
        element('p', {}, 'Si apre openrouter.ai, e confermi lì: non c’è nessuna chiave da copiare.'),
        select('Modello', 'router-model', ROUTED),
        element('p', { class: 'hint' }, 'Solo da chi non conserva ciò che riceve. Un tetto di spesa si sceglie sul sito.'),
      ],
      compatible: [field('Indirizzo', { name: 'address', value: 'https://api.openai.com/v1' }), field('Chiave', { name: 'key', type: 'password' }), field('Modello', { name: 'model', placeholder: 'il nome, come lo scrive il servizio' }), kept()],
      local: [field('Indirizzo', { name: 'local-address', value: 'http://localhost:11434' }), field('Modello', { name: 'local-model', placeholder: 'qwen3-coder' })],
      assistant: [element('p', {}, 'Fagli conoscere Talea una volta sola:'), element('p', { class: 'command mono' }, 'claude mcp add talea -- talea mcp'), element('p', {}, 'Poi chiedigli «Scrivi la guida della pull request 221»: compare qui.')],
    };
    const groups = Object.entries(fields).map(([kind, content]) => element('div', { class: 'llm-fields', 'data-kind': kind, hidden: kind !== 'claude' }, ...content));
    const show = (kind) => groups.forEach((group) => (group.hidden = group.dataset.kind !== kind));
    ask({
      title: 'Chi scrive la guida?',
      content: [
        element(
          'fieldset',
          { class: 'llm-choices' },
          element('legend', { class: 'hint' }, 'Un LLM legge la pull request e la divide in capitoli.'),
          ...Object.entries(CHOICES).map(([kind, { name, detail }]) =>
            element('label', { class: 'llm-choice' }, element('input', { type: 'radio', name: 'kind', value: kind, checked: kind === 'claude', onchange: () => show(kind) }), element('span', {}, element('strong', {}, name), element('span', { class: 'hint' }, detail))),
          ),
        ),
        ...groups,
      ],
      yes: 'Collega',
      no: 'Non ora',
      onYes: (form) => {
        const kind = form.get('kind');
        if (kind === 'claude' && form.get('claude-key') === '') {
          return 'Scrivi la chiave. Nel prototipo va bene qualsiasi testo.';
        }
        if (kind === 'compatible' && form.get('key') === '') {
          return 'Scrivi la chiave. Nel prototipo va bene qualsiasi testo.';
        }
        if (kind === 'compatible' && /^https:\/\/\S+$/.test(form.get('address').trim()) === false) {
          return 'Scrivi un indirizzo che inizia con https://.';
        }
        const model = { claude: form.get('claude-model'), openrouter: form.get('router-model'), compatible: form.get('model').trim() || 'Il modello scelto', local: form.get('local-model').trim() || 'qwen3-coder', assistant: 'Claude Code' }[kind];
        connected = { ...CHOICES[kind], model };
        // La domanda dopo si apre quando questa si è chiusa.
        setTimeout(onDone, 0);
        return undefined;
      },
    });
  }

  /** Che cosa riceve, che cosa no, quanto costa. */
  function askStart(onDone) {
    const { to, note, cost } = connected;
    const { files } = request.size;
    ask({
      title: to === null ? 'Che cosa legge il modello' : `Che cosa mando a ${to}`,
      content: [
        element(
          'ul',
          { class: 'outgoing' },
          element('li', {}, `Le modifiche di ${files - 3} file su ${files}`),
          element('li', {}, 'Il testo intero dei file cambiati, e degli altri file del progetto che chiederà'),
          element('li', {}, `Titolo, descrizione e regole del progetto (${rules}, da main)`),
        ),
        element('p', {}, element('strong', {}, 'Restano fuori 3 file: '), 'package-lock.json e 2 generati. Se ce ne fosse uno che sembra contenere password, resterebbe fuori anche quello.'),
        note !== undefined && element('p', {}, note),
        element('p', {}, `Sono circa 58.000 token: ${cost}.`),
        element('label', { class: 'check' }, element('input', { type: 'checkbox', name: 'always' }), 'In questo progetto non chiederlo più'),
      ].filter(Boolean),
      yes: 'Scrivi la guida',
      no: 'Non ora',
      onYes: (form) => {
        isAlwaysAllowed = form.get('always') !== null;
        onDone();
      },
    });
  }

  Prototype.llm = {
    current: () => connected,
    choose: askWho,
    /** Porta fino alla guida, chiedendo solo ciò che non si sa ancora. */
    start: (onDone) => {
      const next = () => (isAlwaysAllowed ? onDone() : askStart(onDone));
      if (connected === null) {
        askWho(next);
      } else {
        next();
      }
    },
  };
})();
