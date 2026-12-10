<script lang="ts">
  let {
    visible,
    title,
    subtitle = "Originals stay untouched on disk.",
  }: {
    visible: boolean;
    title: string;
    subtitle?: string;
  } = $props();
</script>

<div class="drop-live" aria-live="polite" aria-atomic="true">
  {#if visible}
    <div class="drop-overlay">
      <div class="drop-card">
        <strong>{title}</strong>
        {#if subtitle}
          <span>{subtitle}</span>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .drop-live {
    display: contents;
  }

  .drop-overlay {
    position: fixed;
    inset: 0;
    z-index: 40;
    pointer-events: none;
    background: rgba(34, 38, 31, 0.16);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 2rem;
  }

  .drop-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
    padding: 1.4rem 2rem;
    border-radius: 16px;
    border: 2px dashed var(--accent);
    background: rgba(244, 241, 234, 0.96);
    color: var(--ink);
    box-shadow: 0 16px 40px rgba(28, 31, 26, 0.18);
    text-align: center;
  }

  .drop-card span {
    font-size: 0.85rem;
    color: var(--muted);
  }
</style>
