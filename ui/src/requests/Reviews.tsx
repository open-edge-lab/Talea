import { PersonPicture } from '../accounts/PersonPicture';
import { nameOf } from '../accounts/person';
import type { Review } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useChanges } from '../workspace/context';
import { OpinionMark } from './Mark';

/** Chi ha guardato una richiesta, che cosa ne pensa, e i comandi per dire la propria. */
export function Reviews(props: {
  readonly reviews: readonly Review[];
  /** Falso per chi l'ha aperta: può solo commentare. */
  readonly canReview: boolean;
  /** Vero se intanto sono arrivati altri commit: prima di approvare vanno guardati. */
  readonly hasMoved: boolean;
}) {
  const { reviews, canReview, hasMoved } = props;
  const { requests: messages, number } = useMessages();
  const { detail } = messages;
  const changes = useChanges();
  const own = reviews.find(({ isOwn }) => isOwn);
  return (
    <section aria-label={detail.reviews} className="request-section">
      <h2>
        {detail.reviews} <span className="font-normal text-muted">{number(reviews.length)}</span>
      </h2>
      {reviews.length === 0 && <p className="text-muted">{detail.noReviews}</p>}
      <ul>
        {reviews.map((review, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: le revisioni si rileggono tutte insieme
          <Given key={index} review={review} />
        ))}
      </ul>
      <div className="mt-1 flex flex-wrap gap-2">
        {canReview === true && own?.opinion !== 'approved' && (
          <button
            type="button"
            disabled={hasMoved}
            onClick={() => void changes.approveRequest()}
            className="button"
          >
            {detail.approve}
          </button>
        )}
        {canReview === true && (
          <button
            type="button"
            onClick={() => void changes.commentRequest('request_changes')}
            className="button"
          >
            {detail.askForChanges}
          </button>
        )}
        <button
          type="button"
          onClick={() => void changes.commentRequest('comment')}
          className="button"
        >
          {detail.comment}
        </button>
      </div>
    </section>
  );
}

function Given({ review }: { readonly review: Review }) {
  const { reviewer, opinion, text, isOwn } = review;
  const { requests: messages } = useMessages();
  const name = reviewer.kind === 'person' ? nameOf(reviewer.person) : reviewer.name;
  const picture = reviewer.kind === 'person' ? reviewer.person.picture : null;
  const opinions = isOwn === true ? messages.ownOpinions : messages.opinions;
  return (
    <li>
      <PersonPicture name={name} picture={picture} size="small" />
      <span className="min-w-0 flex-1 wrap-anywhere">
        {isOwn === true ? messages.detail.you : name}
      </span>
      <span className="text-muted">{opinions[opinion]}</span>
      <OpinionMark opinion={opinion} />
      {text !== '' && <blockquote>{text}</blockquote>}
    </li>
  );
}
