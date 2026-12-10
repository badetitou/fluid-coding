import { ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { hiddenCount, hiddenIsApprox, plural, type TreeNode } from './model';
import { FOCUS, NOTE } from './styles';

interface NodeProps {
  node: TreeNode;
  depth: number;
}

const LINE = 'font-mono text-sm leading-normal';
const KIND_COLOUR: Record<string, string> = {
  string: 'text-success',
  number: 'text-warning',
  boolean: 'text-info',
  null: 'text-info',
};

function Leaf({ node }: { node: TreeNode }) {
  return (
    <li className={cn(LINE, 'flex flex-wrap gap-x-2.5 gap-y-1 py-0.5 pl-4')}>
      <span className="font-bold text-foreground [overflow-wrap:anywhere]" title={node.title}>{node.key}</span>
      <span className={cn('min-w-0 whitespace-pre-wrap [overflow-wrap:anywhere]', KIND_COLOUR[node.kind] ?? 'text-foreground/80')}>
        {node.text}
        {node.clipped ? <span className="text-muted-foreground"> (cut)</span> : null}
      </span>
    </li>
  );
}

/** An object or array is a native `<details>`: Enter and Space toggle it, nothing to wire. */
function Branch({ node, depth }: NodeProps) {
  return (
    <li>
      <details open={depth < 2} className="group/branch">
        <summary
          className={cn(
            LINE,
            'flex cursor-pointer list-none flex-wrap items-baseline gap-x-2.5 gap-y-1 rounded-sm px-1 py-0.5 hover:bg-accent [&::-webkit-details-marker]:hidden',
            FOCUS,
          )}
        >
          <ChevronRight
            aria-hidden="true"
            className="size-3.5 flex-none self-center text-muted-foreground transition-transform group-open/branch:rotate-90 motion-reduce:transition-none"
          />
          <span className="font-bold text-foreground [overflow-wrap:anywhere]" title={node.title}>{node.key}</span>
          <span className="text-muted-foreground">{node.text}</span>
        </summary>
        <ul className="m-0 ml-[7px] mt-0.5 flex list-none flex-col gap-0.5 border-l border-line-soft p-0 pl-3">
          {node.children.map((child, index) => (
            <TreeItem key={index} node={child} depth={depth + 1} />
          ))}
          {node.hidden > 0 ? (
            <li className={cn(LINE, 'py-0.5 pl-4 text-muted-foreground')}>
              … and {plural(node.hidden, 'more entry', 'more entries')}{node.approx ? ' or more' : ''} not shown
            </li>
          ) : null}
        </ul>
      </details>
    </li>
  );
}

function TreeItem({ node, depth }: NodeProps) {
  return node.kind === 'object' || node.kind === 'array' ? <Branch node={node} depth={depth} /> : <Leaf node={node} />;
}

/** The JSON-tree fallback: bounded by `buildTree`, rendered as text only (never as HTML). */
export function TreeView({ tree }: { tree: TreeNode }) {
  const hidden = hiddenCount(tree);
  return (
    <div className="flex min-w-0 flex-col gap-2">
      <div className="min-w-0 overflow-x-auto rounded-lg border bg-secondary/40 px-3 py-2.5">
        <ul className="m-0 flex list-none flex-col gap-0.5 p-0" aria-label="Plugin data">
          <TreeItem node={tree} depth={0} />
        </ul>
      </div>
      {hidden > 0 ? <p className={NOTE}>The tree shows part of the data: {plural(hidden, 'entry', 'entries')}{hiddenIsApprox(tree) ? ' or more' : ''} left out.</p> : null}
    </div>
  );
}
