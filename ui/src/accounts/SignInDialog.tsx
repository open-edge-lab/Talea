import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { useCopy } from '../details/use-copy';
import type { ConnectedAccount, HostingService } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { useAccounts } from './accounts';
import { SERVICE_NAMES } from './services';
import { type SignIn, useSignIn } from './use-sign-in';

/** Collega un account: un codice da confermare sul sito, dove l'utente vede a chi dà accesso e a che cosa. */
export function SignInDialog(props: {
  readonly service: HostingService;
  readonly onClose: (account: ConnectedAccount | null) => void;
}) {
  const { service, onClose } = props;
  const { transport, refresh } = useAccounts();
  const { signIn: messages } = useMessages().accounts;
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const signIn = useSignIn({
    transport,
    service,
    onConnected: (account) => {
      refresh();
      onClose(account);
    },
  });
  const name = SERVICE_NAMES[service];

  useEffect(() => dialog.current?.showModal(), []);

  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      onClose={(event) => {
        // Vale solo per questo dialogo, che può stare dentro un altro.
        event.stopPropagation();
        onClose(null);
      }}
      onCancel={(event) => event.stopPropagation()}
      // I tasti della schermata sotto non valgono finché il dialogo è aperto.
      onKeyDown={(event) => event.stopPropagation()}
      className="question"
    >
      <div className="grid gap-3">
        <h2 id={titleId} className="text-[16.5px] leading-[1.3] font-[650]">
          {messages.title(name)}
        </h2>
        <Step signIn={signIn} name={name}>
          <button type="button" onClick={() => onClose(null)} className="button">
            {messages.no}
          </button>
        </Step>
      </div>
    </dialog>
  );
}

/** Ciò che si vede in ogni momento. `children` è il modo di rinunciare. */
function Step(props: {
  readonly signIn: SignIn;
  readonly name: string;
  readonly children: ReactNode;
}) {
  const { signIn, name, children } = props;
  const { step, start } = signIn;
  const { signIn: messages } = useMessages().accounts;
  const again = (
    <div className="mt-1.5 flex justify-end gap-2">
      {children}
      <button type="button" onClick={start} className="button button-primary">
        {messages.again}
      </button>
    </div>
  );
  switch (step.kind) {
    case 'asking':
      return (
        <>
          <p className="appear-late text-muted">{messages.asking(name)}</p>
          <div className="mt-1.5 flex justify-end gap-2">{children}</div>
        </>
      );
    case 'waiting':
      return (
        <Waiting code={step.code} signIn={signIn} name={name}>
          {children}
        </Waiting>
      );
    case 'ended':
      return (
        <>
          <p role="alert" className="notice notice-warning">
            {step.why === 'refused' ? messages.refused(name) : messages.expired}
          </p>
          {again}
        </>
      );
    case 'failed':
      return (
        <>
          <FailureNotice failure={step.failure} />
          {again}
        </>
      );
  }
}

function Waiting(props: {
  readonly code: string;
  readonly signIn: SignIn;
  readonly name: string;
  readonly children: ReactNode;
}) {
  const { code, signIn, name, children } = props;
  const { signIn: messages } = useMessages().accounts;
  const { outcome, copy } = useCopy();
  const [isOpened, setIsOpened] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const start = useRef<HTMLButtonElement>(null);

  useEffect(() => start.current?.focus(), []);

  const open = async () => {
    // Prima si copia: aprendo il browser questa finestra resta dietro.
    await copy(code);
    const refused = await signIn.openPage();
    setFailure(refused);
    setIsOpened(refused === null);
  };

  return (
    <>
      <p>{messages.instructions}</p>
      <p className="sign-in-code">
        <span className="sr-only select-none">{`${messages.code}: `}</span>
        {code}
      </p>
      <p role="status" className="text-center">
        {isOpened === true ? messages.confirming(name) : messages.waiting}
      </p>
      {outcome === 'failed' && <p className="text-removed">{messages.copyFailed}</p>}
      <p className="text-muted">{messages.privacy(name)}</p>
      {failure !== null && <FailureNotice failure={failure} />}
      <div className="mt-1.5 flex justify-end gap-2">
        {children}
        <button
          ref={start}
          type="button"
          onClick={() => void open()}
          className="button button-primary"
        >
          <Icon name="external" />
          {messages.open(name)}
        </button>
      </div>
    </>
  );
}
