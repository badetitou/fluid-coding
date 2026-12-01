import type { ReactNode } from 'react';
import { Disclosure } from '../Disclosure';

/** Collapsed by default: opening it never changes the proposal that Create applies. */
export function SetupDetails({ children }: { children: ReactNode }) {
  return <Disclosure note="name, plugins, questions, or describe it in words">{children}</Disclosure>;
}
