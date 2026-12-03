import { EmptyState } from '../../components/EmptyState';
import { STRUCTURE_INSTALL_COMMAND, STRUCTURE_REPO_URL, isStructureAbsent, type StructureFailure } from './model';

export function StructureLoading() {
  return <EmptyState title="Reading the Structure matrix" detail="Structure analyses the checkout once per commit." />;
}

/** A missing Structure is a setup step with its install command; any other failure shows its code. */
export function StructureFailureState({ failure }: { failure: StructureFailure }) {
  if (isStructureAbsent(failure)) {
    return (
      <EmptyState
        title="Structure is not installed"
        detail="The matrix comes from the structure command. Install it, then reopen this tab."
        action={
          <>
            <code>{STRUCTURE_INSTALL_COMMAND}</code>
            <a href={STRUCTURE_REPO_URL} target="_blank" rel="noreferrer">
              Structure on GitHub
            </a>
          </>
        }
      />
    );
  }
  return (
    <EmptyState
      title="The Structure matrix could not load"
      detail={failure.message}
      action={failure.code ? <code>{failure.code}</code> : undefined}
    />
  );
}
