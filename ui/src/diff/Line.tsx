import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import type { DifferenceLayout } from './DifferenceView';
import type { LineRow, Side } from './line-rows';
import { hasHidden, piecesOf, type Token } from './pieces';
import type { SideTokens } from './use-tokens';
import type { Range } from './words';

/** Una riga più lunga non si legge comunque: di solito è codice compresso. */
const LONGEST_LINE = 5000;
const NO_CHANGES: readonly Range[] = [];

/** Riga del confronto: numeri, segno e testo. */
export function Line(props: {
  readonly row: LineRow;
  readonly tokens: SideTokens;
  readonly layout: DifferenceLayout;
  readonly onExpand: (key: number) => void;
}) {
  const { row, tokens, layout, onExpand } = props;
  if (row.kind === 'fold') {
    return <Fold lines={row.lines} onExpand={() => onExpand(row.key)} />;
  }
  if (row.kind === 'same') {
    const { before, after, text } = row;
    const content = <Text text={text} tokens={tokens.after[after - 1]} changes={NO_CHANGES} />;
    return (
      <div className="code-line">
        <LineNumber value={before} />
        {layout === 'side_by_side' && (
          <>
            <span />
            <span className="code-text-cell">{content}</span>
          </>
        )}
        <LineNumber value={after} />
        <span />
        <span className="code-text-cell">{content}</span>
      </div>
    );
  }
  const { removed, added } = row;
  if (layout === 'side_by_side') {
    return (
      <div className="code-line">
        <Half side={removed} tokens={tokens.before} kind="removed" />
        <Half side={added} tokens={tokens.after} kind="added" />
      </div>
    );
  }
  return (
    <div className="code-line" data-change={removed === null ? 'added' : 'removed'}>
      <LineNumber value={removed?.number ?? null} />
      <LineNumber value={added?.number ?? null} />
      {removed !== null && <Signed side={removed} tokens={tokens.before} sign="−" />}
      {added !== null && <Signed side={added} tokens={tokens.after} sign="+" />}
    </div>
  );
}

/** Metà di una riga affiancata; vuota se dall'altra parte non c'è nulla di corrispondente. */
function Half(props: {
  readonly side: Side | null;
  readonly tokens: readonly (readonly Token[])[];
  readonly kind: 'removed' | 'added';
}) {
  const { side, tokens, kind } = props;
  if (side === null) {
    return <span className="code-half col-span-3" data-change="none" />;
  }
  return (
    <span className="code-half col-span-3 grid grid-cols-subgrid" data-change={kind}>
      <LineNumber value={side.number} />
      <Signed side={side} tokens={tokens} sign={kind === 'removed' ? '−' : '+'} />
    </span>
  );
}

function Signed(props: {
  readonly side: Side;
  readonly tokens: readonly (readonly Token[])[];
  readonly sign: '−' | '+';
}) {
  const { side, tokens, sign } = props;
  return (
    <>
      <span className="select-none">{sign}</span>
      <span className="code-text-cell">
        <Text text={side.text} tokens={tokens[side.number - 1]} changes={side.changes} />
      </span>
    </>
  );
}

function LineNumber(props: { readonly value: number | null }) {
  return <span className="code-number">{props.value}</span>;
}

function Text(props: {
  readonly text: string;
  readonly tokens: readonly Token[] | undefined;
  readonly changes: readonly Range[];
}) {
  const { text, tokens = [], changes } = props;
  // Nelle righe di Windows resta un ritorno a capo invisibile, che non va mostrato.
  const line = text.endsWith('\r') === true ? text.slice(0, -1) : text;
  if (line.length > LONGEST_LINE) {
    return `${line.slice(0, LONGEST_LINE)}…`;
  }
  if (tokens.length === 0 && changes.length === 0 && hasHidden(line) === false) {
    return line;
  }
  return piecesOf(line, tokens, changes).map(({ text: piece, name, isChanged, isHidden }, index) =>
    isHidden === true ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di una riga non cambiano posto
      <HiddenCharacter key={index} character={piece} />
    ) : name === null && isChanged === false ? (
      piece
    ) : (
      <span
        // biome-ignore lint/suspicious/noArrayIndexKey: i pezzi di una riga non cambiano posto
        key={index}
        className={name ?? undefined}
        data-changed={isChanged === true ? true : undefined}
      >
        {piece}
      </span>
    ),
  );
}

/** Al posto di un carattere invisibile, il suo codice. */
function HiddenCharacter(props: { readonly character: string }) {
  const { difference } = useMessages();
  const code = props.character.charCodeAt(0).toString(16).toUpperCase();
  return (
    <span title={difference.hiddenCharacter} className="code-hidden">
      U+{code}
    </span>
  );
}

function Fold(props: { readonly lines: number; readonly onExpand: () => void }) {
  const { difference } = useMessages();
  return (
    <button type="button" className="code-fold" onClick={props.onExpand}>
      <Icon name="unfold" />
      {difference.expand(props.lines)}
    </button>
  );
}
