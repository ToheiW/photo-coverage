<script lang="ts">
  import Modal from "./Modal.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const sections = [
    {
      title: "Navigation",
      items: [
        { keys: ["⌘1", "⌘5"], separator: "–", label: "Switch between Activities, Inbox, Students, Reports, and Backups" },
        { keys: ["?"], label: "Open Keyboard shortcuts" },
      ],
    },
    {
      title: "Search & creation",
      items: [
        { keys: ["⌘F"], label: "Focus search on Activities, Students, and Reports" },
        { keys: ["⌘N"], label: "New activity or student" },
      ],
    },
    {
      title: "Roster & Review queue",
      items: [
        { keys: ["M"], label: "Toggle \"Only missing\" on an activity's Roster" },
        { keys: ["1–3"], label: "Accept candidate 1–3 in the Queue tray" },
      ],
    },
    {
      title: "Photo lightbox",
      items: [
        { keys: ["←", "→"], separator: "/", label: "Previous or next photo" },
        { keys: ["Space", "Enter"], separator: "/", label: "Toggle selection in Inbox, Unassigned, Reports, or Sort" },
        { keys: ["Esc"], label: "Close lightbox" },
      ],
    },
  ];
</script>

<Modal title="Keyboard shortcuts" {onclose} width={500}>
  <div class="groups">
    {#each sections as section (section.title)}
      <section class="group">
        <h3>{section.title}</h3>
        <ul>
          {#each section.items as item (item.label)}
            <li>
              <span class="desc">{item.label}</span>
              <span class="keys">
                {#each item.keys as key, i (key)}
                  {#if i > 0 && item.separator}
                    <span class="sep" aria-hidden="true">{item.separator}</span>
                  {/if}
                  <kbd>{key}</kbd>
                {/each}
              </span>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
</Modal>

<style>
  .groups {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .group h3 {
    margin: 0 0 0.4rem;
    font-size: 0.74rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: 1px solid var(--line);
  }

  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.45rem 0;
    border-bottom: 1px solid var(--line);
    font-size: 0.86rem;
  }

  .desc {
    color: var(--ink);
  }

  .keys {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    flex: none;
  }

  .sep {
    color: var(--muted);
    font-size: 0.78rem;
  }

  kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 1.5rem;
    padding: 0.12rem 0.4rem;
    border-radius: 6px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    box-shadow: 0 1px 0 var(--line);
    font-family: inherit;
    font-size: 0.76rem;
    font-weight: 600;
    color: var(--ink);
  }
</style>
