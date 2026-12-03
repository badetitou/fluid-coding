import '../../styles/structure.css';
import { structureApi } from '../../api/structure';
import { MatrixView } from './MatrixView';
import { StructureStatus } from './StructureStatus';
import { useStructureResource } from './useStructureResource';

const loadMatrix = () => structureApi.matrix();
const loadImpact = () => structureApi.impact();

/** Lazy `structure-matrix` review tab. The impact overlay is optional: the matrix never waits for it. */
function MatrixPage() {
  const [matrix, reload] = useStructureResource(loadMatrix);
  const [impact] = useStructureResource(loadImpact);
  const ready = matrix.phase === 'ready' ? matrix.data : null;
  if (!ready?.matrix) {
    return (
      <section className="page structure-page">
        <StructureStatus resource={matrix} onRetry={reload} subject="matrix" />
      </section>
    );
  }
  return (
    <section className="page structure-page">
      <MatrixView
        matrix={ready.matrix}
        generation={ready.generation}
        rulesSource={ready.rulesSource}
        impact={impact.phase === 'ready' ? (impact.data.impact ?? null) : null}
      />
    </section>
  );
}

export default MatrixPage;
