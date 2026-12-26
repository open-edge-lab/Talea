import { Icon } from '../components/Icon';
import { HiddenCharacter, hasHidden } from '../components/Revealed';
import { useMessages } from '../i18n/language';
import { ChangedLine } from './ChangedLine';
import { addedKey, removedKey } from './choice';
import { type LineColors, type SideColors, tokensOf } from './colors';
import type { DifferenceLayout } from './DifferenceView';
import type { LineRow, Side } from './line-rows';
import { piecesOf, type Token } from './pieces';
import type { Range } from './words';

/** Una riga più lunga non si legge comunque: di solito è codice compresso. */
const LONGEST_LINE = 5000;
const NO_CHANGES: readonly Range[] = [];

/** Riga del confronto: numeri, segno e testo. */
export function Line(props: {
  readonly row: LineRow;
  readonly colors: SideColors;
  readonly layout: DifferenceLayout;
  readonly onExpand: (key: number) => void;
}) {
  const { row, colors, layout, onExpand } = props;
  if (row.kind === 'fold') {
    return <Fold lines={row.lines} onExpand={() => onExpand(row.key)} />;
  }
  if (row.kind === 'same') {
    const { before, after, text } = row;
    const tokens = tokensOf(colors.after, after - 1);
    const content = <Text text={text} tokens={tokens} changes={NO_CHANGES} />;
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
        <Half side={removed} colors={colors.before} sign="−" />
        <Half side={added} colors={colors.after} sign="+" />
      </div>
    );
  }
  // In questa vista di ogni riga c'è un lato solo.
  return (
    <>
      {removed !== null && (
        <ChangedLine line={removedKey(removed.number)} className="code-line">
          <LineNumber value={removed.number} />
          <LineNumber value={null} />
          <Signed side={removed} colors={colors.before} sign="−" />
        </ChangedLine>
      )}
      {added !== null && (
        <ChangedLine line={addedKey(added.number)} className="code-line">
          <LineNumber value={null} />
          <LineNumber value={added.number} />
          <Signed side={added} colors={colors.after} sign="+" />
        </ChangedLine>
      )}
    </>
  );
}

/** Metà di una riga affiancata; vuota se dall'altra parte non c'è nulla di corrispondente. */
function Half(props: {
  readonly side: Side | null;
  readonly colors: LineColors;
  readonly sign: Sign;
}) {
  const { side, colors, sign } = props;
  if (side === null) {
    return <span className="code-half col-span-3" data-change="none" />;
  }
  const line = sign === '+' ? addedKey(side.number) : removedKey(side.number);
  return (
    <ChangedLine line={line} className="code-half col-span-3 grid grid-cols-subgrid">
      <LineNumber value={side.number} />
      <Signed side={side} colors={colors} sign={sign} />
    </ChangedLine>
  );
}

type Sign = '−' | '+';

function Signed(props: { readonly side: Side; readonly colors: LineColors; readonly sign: Sign }) {
  const { side, colors, sign } = props;
  const tokens = tokensOf(colors, side.number - 1);
  return (
    <>
      <span className="select-none">{sign}</span>
      <span className="code-text-cell">
        <Text text={side.text} tokens={tokens} changes={side.changes} />
      </span>
    </>
  );
}

function LineNumber(props: { readonly value: number | null }) {
  return <span className="code-number">{props.value}</span>;
}

function Text(props: {
  readonly text: string;
  readonly tokens: readonly Token[];
  readonly changes: readonly Range[];
}) {
  const { text, tokens, changes } = props;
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

function Fold(props: { readonly lines: number; readonly onExpand: () => void }) {
  const { difference } = useMessages();
  return (
    <button type="button" className="code-fold" onClick={props.onExpand}>
      <Icon name="unfold" />
      {difference.expand(props.lines)}
    </button>
  );
}
