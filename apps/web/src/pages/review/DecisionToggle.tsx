import { ChevronDown, ChevronUp } from 'lucide-react';
import { Button } from '@/components/ui/button';

interface DecisionToggleProps {
  expanded: boolean;
  /** A message is showing, so the bar cannot be folded away. */
  locked: boolean;
  onToggle: () => void;
}

/** Folds the decision bar to this small button and back. */
export function DecisionToggle({ expanded, locked, onToggle }: DecisionToggleProps) {
  const Icon = expanded ? ChevronDown : ChevronUp;
  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      className="max-[720px]:min-h-11"
      aria-expanded={expanded}
      aria-controls="decision-bar-body"
      disabled={locked}
      title={locked ? 'Resolve the message to collapse' : undefined}
      onClick={onToggle}
    >
      Decide <Icon aria-hidden="true" />
    </Button>
  );
}
