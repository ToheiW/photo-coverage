<script module lang="ts">
  export type ReportStatsFilter =
    | { kind: "ready" }
    | { kind: "one-photo" }
    | { kind: "done" }
    | { kind: "category"; categoryId: number };
</script>

<script lang="ts">
  import type { ReportStats, ReportStudent } from "../api";
  import Tooltip from "./Tooltip.svelte";
  import { formatStudentListTooltip, READY_TOOLTIP } from "../tooltipCopy";

  let {
    stats,
    students,
    activeFilter = null,
    onselectFilter,
  }: {
    stats: ReportStats;
    students: ReportStudent[];
    activeFilter?: ReportStatsFilter | null;
    onselectFilter?: (filter: ReportStatsFilter) => void;
  } = $props();

  let percent = $derived(
    stats.total > 0 ? Math.round((stats.ready / stats.total) * 100) : 0,
  );

  function namesFor(predicate: (student: ReportStudent) => boolean): string[] {
    return students
      .filter(predicate)
      .map((student) => student.name)
      .sort((a, b) => a.localeCompare(b, undefined, { sensitivity: "base" }));
  }

  function listHint(
    label: string,
    predicate: (student: ReportStudent) => boolean,
  ): string | null {
    const names = namesFor(predicate);
    if (names.length === 0) return null;
    return formatStudentListTooltip(label, names);
  }

  function combineTooltip(description: string, list: string | null): string {
    return list ? `${description} ${list}.` : description;
  }

  let readyTooltip = $derived(
    combineTooltip(
      READY_TOOLTIP,
      listHint("Ready", (student) => student.ready),
    ),
  );
  let onePhotoTooltip = $derived(
    combineTooltip(
      "Students with a Report activity containing exactly one selected photo.",
      listHint("With one photo", (student) =>
        student.activities.some((activity) => activity.photoCount === 1),
      ),
    ),
  );
  let doneTooltip = $derived(
    combineTooltip(
      "Reports you have reviewed. Done clears automatically when Report selections change.",
      listHint("Marked Done", (student) => student.done),
    ),
  );
  let categoryStats = $derived(
    stats.categories.map((category) => ({
      ...category,
      tone: categoryTone(category.name),
      tooltip: combineTooltip(
        `Students whose report uses an activity in the ${category.name} Category.`,
        listHint(category.name, (student) =>
          student.activities.some(
            (activity) => activity.categoryId === category.id,
          ),
        ),
      ),
    })),
  );

  function categoryTone(name: string): "english" | "ib" | "art" | "other" {
    const lower = name.toLowerCase();
    if (lower === "english") return "english";
    if (lower === "ib") return "ib";
    if (lower === "art") return "art";
    return "other";
  }

  function isActive(filter: ReportStatsFilter): boolean {
    if (!activeFilter || activeFilter.kind !== filter.kind) return false;
    if (filter.kind === "category" && activeFilter.kind === "category") {
      return activeFilter.categoryId === filter.categoryId;
    }
    return true;
  }

  function handleSelect(filter: ReportStatsFilter) {
    onselectFilter?.(filter);
  }
</script>

<section class="card stats" aria-label="Semester report readiness">
  <div
    class="progress"
    role="progressbar"
    aria-label="Reports Ready"
    aria-valuenow={stats.ready}
    aria-valuemin={0}
    aria-valuemax={stats.total}
    aria-valuetext={`${stats.ready} of ${stats.total} Ready`}
  >
    <span style={`width:${percent}%`}></span>
  </div>

  <div class="groups">
    <div class="group" role="group" aria-label="Readiness metrics">
      <Tooltip text={readyTooltip}>
        <button
          type="button"
          class="stat-btn"
          class:active={isActive({ kind: "ready" })}
          aria-pressed={isActive({ kind: "ready" })}
          disabled={!onselectFilter}
          onclick={() => handleSelect({ kind: "ready" })}
        >
          <strong class="tabular-nums">{stats.ready} of {stats.total}</strong>
          <span class="stat-label">Ready</span>
        </button>
      </Tooltip>

      <Tooltip text={onePhotoTooltip}>
        <button
          type="button"
          class="stat-btn"
          class:active={isActive({ kind: "one-photo" })}
          class:warn-stat={stats.onePhoto > 0}
          aria-pressed={isActive({ kind: "one-photo" })}
          disabled={!onselectFilter}
          onclick={() => handleSelect({ kind: "one-photo" })}
        >
          <strong class="tabular-nums">{stats.onePhoto}</strong>
          <span class="stat-label">with one photo</span>
        </button>
      </Tooltip>

      <Tooltip text={doneTooltip}>
        <button
          type="button"
          class="stat-btn"
          class:active={isActive({ kind: "done" })}
          aria-pressed={isActive({ kind: "done" })}
          disabled={!onselectFilter}
          onclick={() => handleSelect({ kind: "done" })}
        >
          <strong class="tabular-nums">{stats.done}</strong>
          <span class="stat-label">marked Done</span>
        </button>
      </Tooltip>
    </div>

    {#if categoryStats.length > 0}
      <div class="divider" aria-hidden="true"></div>
      <div class="group categories" role="group" aria-label="Category metrics">
        {#each categoryStats as category (category.id)}
          {@const filter = { kind: "category" as const, categoryId: category.id }}
          <Tooltip text={category.tooltip}>
            <button
              type="button"
              class="stat-btn cat-stat"
              class:active={isActive(filter)}
              data-category={category.tone}
              aria-pressed={isActive(filter)}
              disabled={!onselectFilter}
              onclick={() => handleSelect(filter)}
            >
              <strong class="tabular-nums">{category.count}</strong>
              <span class="stat-label">
                <span class="cat-dot" aria-hidden="true"></span>
                {category.name}
              </span>
            </button>
          </Tooltip>
        {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  .stats {
    padding: 0.95rem 1.1rem 1rem;
    margin-bottom: 1rem;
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

  .groups {
    display: flex;
    align-items: stretch;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .group {
    display: flex;
    align-items: stretch;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .divider {
    width: 1px;
    background: var(--line);
    align-self: stretch;
    margin: 0.15rem 0;
  }

  .stat-btn {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.12rem;
    padding: 0.38rem 0.65rem;
    border-radius: 10px;
    border: 1px solid transparent;
    background: transparent;
    text-align: left;
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease);
  }

  .stat-btn:disabled {
    cursor: default;
  }

  .stat-btn:not(:disabled):hover {
    background: var(--surface-2);
    border-color: var(--line-hover);
  }

  .stat-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent);
  }

  .stat-btn.active .stat-label {
    color: var(--accent-dark);
  }

  .stat-btn.warn-stat strong {
    color: var(--warn);
  }

  .stat-btn strong {
    font-size: 1.05rem;
    line-height: 1.25;
  }

  .stat-label {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.74rem;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    font-weight: 600;
  }

  .cat-dot {
    width: 0.45rem;
    height: 0.45rem;
    border-radius: 50%;
    background: var(--muted);
    flex: none;
  }

  .cat-stat[data-category="english"] .cat-dot {
    background: #26486b;
  }

  .cat-stat[data-category="ib"] .cat-dot {
    background: #5b375e;
  }

  .cat-stat[data-category="art"] .cat-dot {
    background: #7c421e;
  }

  .cat-stat[data-category="english"].active {
    background: #e5eef6;
    border-color: #26486b;
  }

  .cat-stat[data-category="english"].active .stat-label {
    color: #26486b;
  }

  .cat-stat[data-category="ib"].active {
    background: #f1e8f2;
    border-color: #5b375e;
  }

  .cat-stat[data-category="ib"].active .stat-label {
    color: #5b375e;
  }

  .cat-stat[data-category="art"].active {
    background: #f7eae0;
    border-color: #7c421e;
  }

  .cat-stat[data-category="art"].active .stat-label {
    color: #7c421e;
  }
</style>
