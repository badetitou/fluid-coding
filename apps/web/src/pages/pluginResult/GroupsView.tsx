import { useState } from 'react';
import { ProgressBar } from './ProgressBar';
import type { CellRow, GroupsDisplay, LayerRow } from './shapes';

/** One cell. Its files are only in the DOM while it is open, so a change of hundreds of cells stays light. */
function Cell({ cell }: { cell: CellRow }) {
  const [open, setOpen] = useState(false);
  return (
    <li className="pr-cell">
      <button type="button" className="pr-cell-head" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="pr-key">{cell.label}</span>
        <span className="pr-meta">{cell.summary}</span>
      </button>
      {cell.progress ? <ProgressBar progress={cell.progress} /> : null}
      {open ? (
        <ul className="pr-files" aria-label={`Files of ${cell.label}`}>
          {cell.files.map((file) => (
            <li key={file.path} className="pr-file">
              <span className="pr-value" title={file.path}>{file.path}</span>
              <span className="pr-meta">
                {file.entities.toLocaleString('en')} {file.entities === 1 ? 'entity' : 'entities'}
                {file.state ? `, ${file.state === 'changed' ? 'changed since viewed' : file.state}` : ''}
              </span>
            </li>
          ))}
          {cell.note ? <li className="pr-note">{cell.note}</li> : null}
        </ul>
      ) : null}
    </li>
  );
}

function Layer({ layer }: { layer: LayerRow }) {
  return (
    <section className="pr-layer" aria-label={`Layer ${layer.label}`}>
      <header className="pr-layer-head">
        <h3 className="pr-layer-title">{layer.label}</h3>
        <span className="pr-meta">{layer.summary}</span>
      </header>
      {layer.progress ? <ProgressBar progress={layer.progress} /> : null}
      <ul className="pr-cells">
        {layer.cells.map((cell) => (
          <Cell key={cell.id} cell={cell} />
        ))}
      </ul>
      {layer.note ? <p className="pr-note">{layer.note}</p> : null}
    </section>
  );
}

/** The `groups` shape: the change by layer, then cell, with a review roll-up when the plugin sent one. */
export function GroupsView({ display }: { display: GroupsDisplay }) {
  return (
    <div className="pr-groups">
      <p className="pr-note">
        {display.empty ? `Changed entities: ${display.empty}.` : `${display.summary}. Scope: ${display.scope}.`}
      </p>
      {display.progress ? <ProgressBar progress={display.progress} /> : null}
      {display.layers.map((layer) => (
        <Layer key={layer.id} layer={layer} />
      ))}
      {display.notes.map((note) => (
        <p key={note} className="pr-note">
          {note}
        </p>
      ))}
    </div>
  );
}
