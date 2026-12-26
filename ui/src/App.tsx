import { useEffect, useState } from 'react';
import { assertNever } from './assert-never';
import { ErrorBoundary } from './components/ErrorBoundary';
import { SignedOut } from './components/SignedOut';
import { useMessages } from './i18n/language';
import { connect, type Session } from './transport/session';
import { Workspace } from './workspace/Workspace';

export function App() {
  const [session, setSession] = useState<Session>({ kind: 'connecting' });

  useEffect(() => {
    let isCurrent = true;
    const show = (next: Session) => {
      if (isCurrent === true) {
        setSession(next);
      }
    };
    const signOut = () => show({ kind: 'signed_out', failure: null });
    const start = async () => show(await connect(signOut));
    void start();
    return () => {
      isCurrent = false;
    };
  }, []);

  return <Screen session={session} />;
}

function Screen(props: { readonly session: Session }) {
  const messages = useMessages();
  const { session } = props;
  switch (session.kind) {
    case 'connecting':
      return <p className="appear-late p-6 text-muted">{messages.connecting}</p>;
    case 'connected':
      return (
        <ErrorBoundary>
          <Workspace transport={session.transport} shell={session.shell} />
        </ErrorBoundary>
      );
    case 'signed_out':
      return <SignedOut failure={session.failure} />;
    default:
      return assertNever(session);
  }
}
