import { useBrowserPanel } from '../../hooks/useBrowserPanel';
import { BrowserPanelView } from './BrowserPanelView';

interface BrowserPanelProps {
  /** True while a chat run is working; the page is re-read when it stops. */
  running: boolean;
}

/** The dock's browser tab: the server's current page and the address field to open another. */
export function BrowserPanel({ running }: BrowserPanelProps) {
  const { state, onAddress, onOpen } = useBrowserPanel(running);
  return <BrowserPanelView view={state} onAddress={onAddress} onOpen={onOpen} />;
}
