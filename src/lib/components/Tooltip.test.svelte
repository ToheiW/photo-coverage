<script lang="ts">
  import Tooltip from "./Tooltip.svelte";
</script>

<Tooltip text="Two activities from different Categories." focusable underline>
  <span>Ready</span>
</Tooltip>

<Tooltip text="Teacher sign-off." focusable underline>
  <span>Done</span>
</Tooltip>

<Tooltip text="Adds report photos to folders.">
  <button type="button">Export reports</button>
</Tooltip>
