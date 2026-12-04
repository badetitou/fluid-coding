import { hiddenCount, hiddenIsApprox, plural, type TreeNode } from './model';

interface NodeProps {
  node: TreeNode;
  depth: number;
}

function Leaf({ node }: { node: TreeNode }) {
  return (
    <li className="pr-leaf">
      <span className="pr-key" title={node.title}>{node.key}</span>
      <span className="pr-value" data-kind={node.kind}>
        {node.text}
        {node.clipped ? <span className="pr-meta"> (cut)</span> : null}
      </span>
    </li>
  );
}

/** An object or array is a native `<details>`: Enter and Space toggle it, nothing to wire. */
function Branch({ node, depth }: NodeProps) {
  return (
    <li className="pr-branch">
      <details open={depth < 2}>
        <summary>
          <span className="pr-key" title={node.title}>{node.key}</span>
          <span className="pr-meta">{node.text}</span>
        </summary>
        <ul className="pr-children">
          {node.children.map((child, index) => (
            <TreeItem key={index} node={child} depth={depth + 1} />
          ))}
          {node.hidden > 0 ? <li className="pr-more">… and {plural(node.hidden, 'more entry', 'more entries')}{node.approx ? ' or more' : ''} not shown</li> : null}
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
    <div className="pr-tree-wrap">
      <div className="pr-tree">
        <ul className="pr-children" aria-label="Plugin data">
          <TreeItem node={tree} depth={0} />
        </ul>
      </div>
      {hidden > 0 ? <p className="pr-note">The tree shows part of the data: {plural(hidden, 'entry', 'entries')}{hiddenIsApprox(tree) ? ' or more' : ''} left out.</p> : null}
    </div>
  );
}
