<script module lang="ts">
  let nextId = 0;
  let closeCurrent: (() => void) | undefined;
</script>

<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";

  const CLOSE_GRACE_MS = 120;
  const FOCUSABLE_CHILD_SELECTOR = [
    "button:not([disabled])",
    "a[href]",
    "input:not([disabled]):not([type='hidden'])",
    "select:not([disabled])",
    "textarea:not([disabled])",
    "[tabindex]:not([tabindex='-1'])",
  ].join(", ");

  let {
    text,
    children,
    focusable = false,
    underline = false,
    delay = 400,
    disabled = false,
  }: {
    text: string;
    children: Snippet;
    focusable?: boolean;
    underline?: boolean;
    delay?: number;
    disabled?: boolean;
  } = $props();

  const id = `tooltip-${++nextId}`;
  let host = $state<HTMLSpanElement>();
  let popover = $state<HTMLSpanElement>();
  let open = $state(false);
  let positioned = $state(false);
  let left = $state(0);
  let top = $state(0);
  let openTimer: ReturnType<typeof setTimeout> | undefined;
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  let described: HTMLElement | undefined;
  let previousDescription: string | null = null;

  function clearOpenTimer() {
    if (openTimer !== undefined) clearTimeout(openTimer);
    openTimer = undefined;
  }

  function clearCloseTimer() {
    if (closeTimer !== undefined) clearTimeout(closeTimer);
    closeTimer = undefined;
  }

  function clearTimers() {
    clearOpenTimer();
    clearCloseTimer();
  }

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function position() {
    if (!open || !host || !popover) return;
    const trigger = host.getBoundingClientRect();
    const tooltip = popover.getBoundingClientRect();
    const gap = 8;
    const edge = 8;

    left = Math.min(
      Math.max(trigger.left + (trigger.width - tooltip.width) / 2, edge),
      Math.max(edge, window.innerWidth - tooltip.width - edge),
    );

    const above = trigger.top - tooltip.height - gap;
    const below = trigger.bottom + gap;
    top = above >= edge ? above : below;
    top = Math.min(
      top,
      Math.max(edge, window.innerHeight - tooltip.height - edge),
    );
    positioned = true;
  }

  function resolveTarget(candidate?: HTMLElement): HTMLElement | undefined {
    if (candidate && candidate !== host) return candidate;
    if (!host) return undefined;
    if (focusable) return host;
    return host.querySelector<HTMLElement>(FOCUSABLE_CHILD_SELECTOR) ?? host;
  }

  function describe(element: HTMLElement) {
    if (described === element) return;
    restoreDescription();
    described = element;
    previousDescription = element.getAttribute("aria-describedby");
    const descriptions =
      previousDescription?.split(/\s+/).filter(Boolean) ?? [];
    if (!descriptions.includes(id)) descriptions.push(id);
    element.setAttribute("aria-describedby", descriptions.join(" "));
  }

  function restoreDescription() {
    if (!described) return;
    if (previousDescription === null) {
      described.removeAttribute("aria-describedby");
    } else {
      described.setAttribute("aria-describedby", previousDescription);
    }
    described = undefined;
    previousDescription = null;
  }

  async function show(candidate?: HTMLElement) {
    clearTimers();
    if (disabled) return;
    const target = resolveTarget(candidate);
    if (!target) return;
    describe(target);
    if (open) {
      position();
      return;
    }
    closeCurrent?.();
    closeCurrent = hide;
    positioned = false;
    open = true;
    await tick();
    position();
  }

  function showAfterDelay() {
    clearCloseTimer();
    if (disabled) return;
    if (open) return;
    clearOpenTimer();
    openTimer = setTimeout(() => void show(), delay);
  }

  function scheduleHide() {
    clearOpenTimer();
    if (!open) return;
    clearCloseTimer();
    closeTimer = setTimeout(() => hide(), CLOSE_GRACE_MS);
  }

  function hide() {
    clearTimers();
    open = false;
    positioned = false;
    restoreDescription();
    if (closeCurrent === hide) closeCurrent = undefined;
  }

  function focusIn(event: FocusEvent) {
    if (disabled) return;
    const target = event.target instanceof HTMLElement ? event.target : host;
    void show(target);
  }

  function focusOut(event: FocusEvent) {
    if (
      event.relatedTarget instanceof Node &&
      (host?.contains(event.relatedTarget) ||
        popover?.contains(event.relatedTarget))
    ) {
      return;
    }
    hide();
  }

  function keyDown(event: KeyboardEvent) {
    if (event.key !== "Escape" || !open) return;
    event.stopPropagation();
    hide();
  }

  function windowKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && open) hide();
  }

  $effect(() => {
    if (disabled && open) {
      hide();
    } else if (disabled) {
      clearTimers();
    }
  });

  onMount(() => {
    window.addEventListener("resize", position);
    window.addEventListener("scroll", position, true);
    window.addEventListener("keydown", windowKeyDown);
    return () => {
      hide();
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", position, true);
      window.removeEventListener("keydown", windowKeyDown);
    };
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_static_element_interactions -->
<span
  class="tooltip-trigger"
  class:underline
  data-tooltip-trigger
  bind:this={host}
  role={underline ? "term" : undefined}
  tabindex={focusable ? 0 : undefined}
  onpointerenter={showAfterDelay}
  onpointerleave={scheduleHide}
  onfocusin={focusIn}
  onfocusout={focusOut}
  onkeydown={keyDown}
>
  {@render children()}
  {#if open && !disabled}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <span
      class="tooltip-popover"
      data-positioned={positioned}
      role="tooltip"
      id={id}
      bind:this={popover}
      use:portal
      style={`left:${left}px;top:${top}px`}
      onpointerenter={clearCloseTimer}
      onpointerleave={scheduleHide}
    >
      {text}
    </span>
  {/if}
</span>

<style>
  .tooltip-trigger {
    display: inline-flex;
    min-width: 0;
  }

  .tooltip-trigger.underline {
    text-decoration-line: underline;
    text-decoration-style: dotted;
    text-decoration-color: color-mix(in srgb, currentColor 55%, transparent);
    text-underline-offset: 0.22em;
    cursor: help;
  }

  .tooltip-trigger:focus-visible {
    border-radius: 3px;
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .tooltip-popover {
    position: fixed;
    z-index: 1000;
    width: max-content;
    max-width: min(19rem, calc(100vw - 16px));
    padding: 0.45rem 0.6rem;
    border: 1px solid rgba(255, 253, 248, 0.14);
    border-radius: 6px;
    background: var(--ink);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.22);
    color: #fff;
    font-size: 0.76rem;
    font-weight: 500;
    line-height: 1.35;
    letter-spacing: normal;
    text-align: left;
    text-transform: none;
    white-space: normal;
    pointer-events: auto;
  }

  .tooltip-popover[data-positioned="false"] {
    visibility: hidden;
  }
</style>
