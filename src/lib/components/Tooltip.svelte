<script module lang="ts">
  let nextId = 0;
  let closeCurrent: (() => void) | undefined;
</script>

<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";

  let {
    text,
    children,
    focusable = false,
    underline = false,
    delay = 400,
  }: {
    text: string;
    children: Snippet;
    focusable?: boolean;
    underline?: boolean;
    delay?: number;
  } = $props();

  const id = `tooltip-${++nextId}`;
  let host = $state<HTMLSpanElement>();
  let popover = $state<HTMLSpanElement>();
  let open = $state(false);
  let positioned = $state(false);
  let left = $state(0);
  let top = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let described: HTMLElement | undefined;
  let previousDescription: string | null = null;

  function clearTimer() {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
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
    top = Math.min(top, Math.max(edge, window.innerHeight - tooltip.height - edge));
    positioned = true;
  }

  function describe(element: HTMLElement) {
    if (described === element) return;
    restoreDescription();
    described = element;
    previousDescription = element.getAttribute("aria-describedby");
    const descriptions = previousDescription?.split(/\s+/).filter(Boolean) ?? [];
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

  async function show(target = host) {
    clearTimer();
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
    clearTimer();
    timer = setTimeout(() => void show(host), delay);
  }

  function hide() {
    clearTimer();
    open = false;
    positioned = false;
    restoreDescription();
    if (closeCurrent === hide) closeCurrent = undefined;
  }

  function focusIn(event: FocusEvent) {
    const target = event.target instanceof HTMLElement ? event.target : host;
    void show(target);
  }

  function focusOut(event: FocusEvent) {
    if (
      event.relatedTarget instanceof Node &&
      host?.contains(event.relatedTarget)
    ) {
      return;
    }
    hide();
  }

  function keyDown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    hide();
  }

  function windowKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && open) hide();
  }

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
  role={underline ? "term" : "group"}
  tabindex={focusable ? 0 : undefined}
  onpointerenter={showAfterDelay}
  onpointerleave={hide}
  onfocusin={focusIn}
  onfocusout={focusOut}
  onkeydown={keyDown}
>
  {@render children()}
  {#if open}
    <span
      class="tooltip-popover"
      data-positioned={positioned}
      role="tooltip"
      id={id}
      bind:this={popover}
      use:portal
      style={`left:${left}px;top:${top}px`}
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
    border: 1px solid var(--line);
    border-radius: 6px;
    background: #20252b;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.22);
    color: #fff;
    font-size: 0.76rem;
    font-weight: 500;
    line-height: 1.35;
    letter-spacing: normal;
    text-align: left;
    text-transform: none;
    white-space: normal;
    pointer-events: none;
  }

  .tooltip-popover[data-positioned="false"] {
    visibility: hidden;
  }
</style>
