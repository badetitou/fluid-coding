import type { ReactNode } from 'react';
import { parseBlocks, type Block, type Inline } from './markdownModel';

interface MarkdownProps {
  source: string;
  className?: string;
  /** Marks the last block with the streaming caret while the agent is still writing. */
  streaming?: boolean;
}

// Chat headings stay small: the message is not a document, so h1 and h2 both read as h3.
const HEADING_TAGS = { 1: 'h3', 2: 'h3', 3: 'h4', 4: 'h5', 5: 'h5', 6: 'h5' } as const;

function renderInline(nodes: Inline[]): ReactNode[] {
  return nodes.map((node, index) => {
    switch (node.kind) {
      case 'text': return node.text;
      case 'break': return <br key={index} />;
      case 'code': return <code key={index}>{node.text}</code>;
      case 'strong': return <strong key={index}>{renderInline(node.children)}</strong>;
      case 'em': return <em key={index}>{renderInline(node.children)}</em>;
      case 'link': return <a key={index} href={node.href} target="_blank" rel="noopener noreferrer">
        {renderInline(node.children)}</a>;
    }
  });
}

function renderBlock(block: Block, index: number): ReactNode {
  switch (block.kind) {
    case 'heading': {
      const Tag = HEADING_TAGS[block.level as keyof typeof HEADING_TAGS] ?? 'h5';
      return <Tag key={index}>{renderInline(block.children)}</Tag>;
    }
    case 'paragraph': return <p key={index}>{renderInline(block.children)}</p>;
    case 'list': {
      const items = block.items.map((item, itemIndex) => <li key={itemIndex}>{renderInline(item)}</li>);
      return block.ordered
        ? <ol key={index} start={block.start}>{items}</ol>
        : <ul key={index}>{items}</ul>;
    }
    case 'code': return <pre key={index}><code>{block.text}</code></pre>;
  }
}

/** A chat message as Markdown. Built from React elements only: nothing is set as HTML. */
export function Markdown({ source, className, streaming }: MarkdownProps) {
  const classes = ['chat-markdown', className, streaming ? 'chat-markdown--streaming' : null].filter(Boolean).join(' ');
  return <div className={classes}>{parseBlocks(source).map(renderBlock)}</div>;
}
