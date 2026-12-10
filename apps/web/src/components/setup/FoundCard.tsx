import { repoCountLabel } from '../../lib/setupFolder';
import { Card, CardContent } from '@/components/ui/card';
import { Pill } from '../Pill';
import { Note } from './Field';

interface FoundCardProps {
  name: string;
  repoCount: number;
  languages: readonly string[];
}

export function FoundCard({ name, repoCount, languages }: FoundCardProps) {
  return (
    <Card
      aria-label="Project found"
      className="py-0 animate-in fade-in-0 slide-in-from-bottom-1 duration-200 motion-reduce:animate-none"
    >
      <CardContent className="grid gap-1.5 px-4 py-3.5">
        <div className="flex min-w-0 items-center justify-between gap-2.5">
          <strong className="min-w-0 text-lg [overflow-wrap:anywhere]">{name}</strong>
          <Pill tone="good" dot>Found</Pill>
        </div>
        <Note>
          {repoCountLabel(repoCount)}
          {languages.length ? ` · ${languages.join(', ')}` : ' · no language detected'}
        </Note>
      </CardContent>
    </Card>
  );
}
