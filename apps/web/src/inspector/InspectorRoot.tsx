import { useSyncExternalStore } from 'react';
import { EntityMenu } from './EntityMenu';
import { InspectorWindow } from './InspectorWindow';
import { closeEntityMenu, closeInspector, getState, subscribe } from './store';

/** The lazy half of the inspector: draws whatever the store says is open. */
function InspectorRoot() {
  const { target, menu } = useSyncExternalStore(subscribe, getState, getState);
  return (
    <>
      {target ? <InspectorWindow key={target.key} request={target} onClose={closeInspector} /> : null}
      {menu ? <EntityMenu key={`${menu.key}:${menu.anchor.x}:${menu.anchor.y}`} request={menu} onClose={closeEntityMenu} /> : null}
    </>
  );
}

export default InspectorRoot;
