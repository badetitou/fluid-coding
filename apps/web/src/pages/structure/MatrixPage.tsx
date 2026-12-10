import '../../styles/structure.css';
import { ViewShell } from '../../components/view/ViewShell';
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
      <ViewShell className="structure-page">
        <StructureStatus resource={matrix} onRetry={reload} subject="matrix" />
      </ViewShell>
    );
  }
  return <MatrixView matrix={ready.matrix} impact={impact.phase === 'ready' ? (impact.data.impact ?? null) : null} />;
}

export default MatrixPage;
