<script lang="ts">
  import type { ReportStats, ReportStudent } from "../api";
  import Tooltip from "./Tooltip.svelte";
  import { formatStudentListTooltip, READY_TOOLTIP } from "../tooltipCopy";

  let { stats, students }: { stats: ReportStats; students: ReportStudent[] } =
    $props();

  let percent = $derived(
    stats.total > 0 ? Math.round((stats.ready / stats.total) * 100) : 0,
  );

  function namesFor(predicate: (student: ReportStudent) => boolean): string[] {
    return students
      .filter(predicate)
      .map((student) => student.name)
      .sort((a, b) => a.localeCompare(b, undefined, { sensitivity: "base" }));
  }

  function statTooltip(
    label: string,
    predicate: (student: ReportStudent) => boolean,
  ): string | null {
    const names = namesFor(predicate);
    if (names.length === 0 || names.length >= stats.total) return null;
    return formatStudentListTooltip(label, names);
  }

  let readyTooltip = $derived(statTooltip("Ready", (student) => student.ready));
  let onePhotoTooltip = $derived(
    statTooltip("With one photo", (student) =>
      student.activities.some((activity) => activity.photoCount === 1),
    ),
  );
  let doneTooltip = $derived(
    statTooltip("Marked Done", (student) => student.done),
  );
  let categoryStats = $derived(
    stats.categories.map((category) => ({
      ...category,
      tooltip: statTooltip(category.name, (student) =>
        student.activities.some((activity) => activity.categoryId === category.id),
      ),
    })),
  );
</script>

{#snippet countValue(value: number, tooltip: string | null)}
  {#if tooltip}
    <Tooltip text={tooltip} focusable underline>
      {value}
    </Tooltip>
  {:else}
    {value}
  {/if}
{/snippet}

<div class="card stats">
  <div class="progress" aria-hidden="true">
    <span style={`width:${percent}%`}></span>
  </div>
  <div class="numbers">
    <div class="stat">
      <strong>
        {@render countValue(stats.ready, readyTooltip)} of {stats.total}
      </strong>
      <Tooltip text={READY_TOOLTIP} focusable underline>
        <span class="stat-label">Ready</span>
      </Tooltip>
    </div>
    <div class="stat">
      <strong>
        {@render countValue(stats.onePhoto, onePhotoTooltip)}
      </strong>
      <Tooltip
        text="Students with a Report activity containing exactly one selected photo."
        focusable
        underline
      >
        <span class="stat-label">with one photo</span>
      </Tooltip>
    </div>
    {#each categoryStats as category (category.id)}
      <div class="stat">
        <strong>
          {@render countValue(category.count, category.tooltip)}
        </strong>
        <Tooltip
          text={`Students whose report uses an activity in the ${category.name} Category.`}
          focusable
          underline
        >
          <span class="stat-label">{category.name}</span>
        </Tooltip>
      </div>
    {/each}
    <div class="stat">
      <strong>
        {@render countValue(stats.done, doneTooltip)}
      </strong>
      <Tooltip
        text="Reports the teacher has reviewed. Done clears automatically when selections change."
        focusable
        underline
      >
        <span class="stat-label">marked Done</span>
      </Tooltip>
    </div>
  </div>
</div>

<style>
  .stats {
    padding: 1rem 1.1rem 1.05rem;
    margin-bottom: 1.1rem;
  }

  .progress {
    height: 6px;
    border-radius: 999px;
    background: var(--line);
    overflow: hidden;
    margin-bottom: 0.85rem;
  }

  .progress span {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 999px;
    transition: width var(--motion) var(--ease);
  }

  .numbers {
    display: flex;
    gap: 1.6rem;
    flex-wrap: wrap;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }

  .stat strong {
    font-size: 1.05rem;
  }

  .stat-label {
    font-size: 0.76rem;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
</style>
