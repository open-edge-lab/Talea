import { useEffect, useState } from 'react';
import { assertNever } from './assert-never';
import { SignedOut } from './components/SignedOut';
import { Workspace } from './components/Workspace';
import { useMessages } from './i18n/language';
import { connect, type Session } from './transport/session';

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

  return (
    <main className="mx-auto flex max-w-3xl flex-col gap-6 p-6">
      <Screen session={session} />
    </main>
  );
}

function Screen(props: { readonly session: Session }) {
  const messages = useMessages();
  const { session } = props;
  switch (session.kind) {
    case 'connecting':
      return <p className="text-sm text-muted">{messages.connecting}</p>;
    case 'connected':
      return <Workspace transport={session.transport} shell={session.shell} />;
    case 'signed_out':
      return <SignedOut failure={session.failure} />;
    default:
      return assertNever(session);
  }
}
