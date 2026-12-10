import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { CircleAlert, CircleHelp } from 'lucide-react';
import { Note } from './Field';

interface ReviewNoticesProps {
  warnings: string[];
  questions: string[];
}

function NoticeList({ items, title, label, tone }: { items: string[]; title: string; label: string; tone: 'info' | 'warning' }) {
  const Glyph = tone === 'info' ? CircleHelp : CircleAlert;
  return (
    <Alert
      role="region"
      aria-label={label}
      className={tone === 'info' ? 'border-info/45 [&>svg]:text-info' : 'border-warning/45 [&>svg]:text-warning'}
    >
      <Glyph aria-hidden="true" />
      <AlertTitle>{title}</AlertTitle>
      <AlertDescription>
        <ul className="list-disc pl-4 [overflow-wrap:anywhere]">
          {items.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </AlertDescription>
    </Alert>
  );
}

export function ReviewNotices({ warnings, questions }: ReviewNoticesProps) {
  if (!warnings.length && !questions.length) {
    return <Note>No open questions or warnings.</Note>;
  }
  return (
    <div className="grid gap-3">
      {questions.length ? <NoticeList items={questions} title="Questions to confirm" label="Open questions" tone="info" /> : null}
      {warnings.length ? <NoticeList items={warnings} title="Warnings" label="Warnings" tone="warning" /> : null}
    </div>
  );
}
