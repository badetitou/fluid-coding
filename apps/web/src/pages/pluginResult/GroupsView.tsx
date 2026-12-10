import { useState } from 'react';
import { ProgressBar } from './ProgressBar';
import type { CellRow, GroupsDisplay, LayerRow } from './shapes';
import { FOCUS, NOTE } from './styles';

/** One cell. Its files are only in the DOM while it is open, so a change of hundreds of cells stays light. */
function Cell({ cell }: { cell: CellRow }) {
  const [open, setOpen] = useState(false);
  return (
    <li className="flex flex-col gap-1 border-l border-line-soft py-1 pr-0 pl-2.5">
      <button type="button" className={`flex flex-wrap items-baseline gap-x-2.5 gap-y-1 cursor-pointer rounded-sm px-1 py-0.5 text-left hover:bg-secondary ${FOCUS}`} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span>{cell.label}</span>
        <span className="text-muted-foreground">{cell.summary}</span>
      </button>
      {cell.progress ? <ProgressBar progress={cell.progress} /> : null}
      {open ? (
        <ul className="m-0 flex list-none flex-col gap-1 p-0" aria-label={`Files of ${cell.label}`}>
          {cell.files.map((file) => (
            <li key={file.path} className="flex flex-wrap gap-x-2.5 gap-y-0.5 pl-3.5 font-mono text-sm leading-normal">
              <span title={file.path}>{file.path}</span>
              <span className="text-muted-foreground">
                {file.entities.toLocaleString('en')} {file.entities === 1 ? 'entity' : 'entities'}
                {file.state ? `, ${file.state === 'changed' ? 'changed since viewed' : file.state}` : ''}
              </span>
            </li>
          ))}
          {cell.note ? <li className={NOTE}>{cell.note}</li> : null}
        </ul>
      ) : null}
    </li>
  );
}

function Layer({ layer }: { layer: LayerRow }) {
  return (
    <section className="flex min-w-0 flex-col gap-1.5 rounded-md border bg-(--bg-2) px-3 py-2.5" aria-label={`Layer ${layer.label}`}>
      <header className="flex flex-wrap items-baseline gap-x-2.5 gap-y-1">
        <h3 className="m-0 text-base">{layer.label}</h3>
        <span className="text-muted-foreground">{layer.summary}</span>
      </header>
      {layer.progress ? <ProgressBar progress={layer.progress} /> : null}
      <ul className="m-0 flex list-none flex-col gap-1 p-0">
        {layer.cells.map((cell) => (
          <Cell key={cell.id} cell={cell} />
        ))}
      </ul>
      {layer.note ? <p className={NOTE}>{layer.note}</p> : null}
    </section>
  );
}

/** The `groups` shape: the change by layer, then cell, with a review roll-up when the plugin sent one. */
export function GroupsView({ display }: { display: GroupsDisplay }) {
  return (
    <div className="flex min-w-0 flex-col gap-2.5">
      <p className={NOTE}>
        {display.empty ? `Changed entities: ${display.empty}.` : `${display.summary}. Scope: ${display.scope}.`}
      </p>
      {display.progress ? <ProgressBar progress={display.progress} /> : null}
      {display.layers.map((layer) => (
        <Layer key={layer.id} layer={layer} />
      ))}
      {display.notes.map((note) => (
        <p key={note} className={NOTE}>
          {note}
        </p>
      ))}
    </div>
  );
}
