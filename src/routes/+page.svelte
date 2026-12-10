<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { api, errorMessage } from "$lib/api";
  import { beginLaunch } from "$lib/launchPrompt";
  import ActivityForm from "$lib/components/ActivityForm.svelte";
  import StudentForm from "$lib/components/StudentForm.svelte";

  let loading = $state(true);
  let error = $state("");
  let studentCount = $state(0);
  let activityOpen = $state(false);
  let studentOpen = $state(false);

  async function boot() {
    loading = true;
    error = "";
    try {
      const [activities, last] = await Promise.all([
        api.listActivities(null),
        api.getLastActivityId().catch(() => null),
      ]);
      if (activities.length > 0) {
        beginLaunch(last);
        await goto("/activities", { replaceState: true });
        return;
      }
      beginLaunch(null);
      studentCount = (await api.listStudents()).length;
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  onMount(boot);
</script>

{#if loading}
  <p class="muted" role="status">Loading…</p>
{:else if error}
  <div class="welcome">
    <h1>Could not open Photo Coverage</h1>
    <div class="error-block" role="alert">
      <p class="banner-error">{error}</p>
      <button class="btn primary" type="button" onclick={() => void boot()}>
        Retry
      </button>
    </div>
  </div>
{:else}
  <div class="welcome">
    <h1>Know who you still need photos of.</h1>
    <p class="lead">
      Every activity keeps its own Roster and a manual photo count per student,
      so Coverage gaps are easy to spot. Photos you drop into the Inbox or add
      to an activity are copied safely into your Vault.
    </p>

    <div class="steps">
      <div class="card step">
        <span
          class="num"
          class:done={studentCount > 0}
          aria-hidden="true"
        >
          {studentCount > 0 ? "✓" : "1"}
        </span>
        <div>
          <h2>Add your students</h2>
          <p class="muted">
            {studentCount > 0
              ? `${studentCount} ${studentCount === 1 ? "student" : "students"} ready.`
              : "Names and an optional picture. You can add more later."}
          </p>
        </div>
        <button
          class="btn"
          class:primary={studentCount === 0}
          type="button"
          onclick={() => (studentOpen = true)}
        >
          Add student
        </button>
      </div>

      <div class="card step">
        <span class="num" aria-hidden="true">2</span>
        <div>
          <h2>Create an activity</h2>
          <p class="muted">
            It starts with every active student on the Roster; remove whoever
            wasn't there.
          </p>
        </div>
        <button
          class="btn"
          class:primary={studentCount > 0}
          type="button"
          onclick={() => (activityOpen = true)}
        >
          New activity
        </button>
      </div>

      <div class="card step">
        <span class="num" aria-hidden="true">3</span>
        <div>
          <h2>Drop photos into the Inbox</h2>
          <p class="muted">
            Drop classroom photos onto this window or the Dock icon anytime,
            then file them into activities when you're ready.
          </p>
        </div>
        <a class="btn" href="/inbox">Open Inbox</a>
      </div>
    </div>

    <p class="muted foot">
      Looking for something? <a href="/activities">Browse activities</a>,
      <a href="/inbox">open the Inbox</a>, or
      <a href="/students">browse students</a>.
    </p>
  </div>

  {#if activityOpen}
    <ActivityForm
      onclose={() => (activityOpen = false)}
      onsaved={async (id) => {
        activityOpen = false;
        await goto(`/activities/${id}`);
      }}
    />
  {/if}

  {#if studentOpen}
    <StudentForm
      onclose={() => (studentOpen = false)}
      onsaved={() => {
        studentOpen = false;
        studentCount += 1;
      }}
    />
  {/if}
{/if}

<style>
  .welcome {
    max-width: 640px;
    margin: 3rem auto 0;
  }

  .lead {
    color: var(--muted);
    font-size: 1.02rem;
    margin: 0.45rem 0 1.6rem;
  }

  .error-block {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.85rem;
    margin-top: 1rem;
  }

  .error-block .banner-error {
    width: 100%;
    margin: 0;
  }

  .steps {
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
  }

  .step {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 1rem 1.15rem;
  }

  .step > div {
    flex: 1;
  }

  .step h2 {
    font-size: 1rem;
  }

  .step p {
    margin: 0.2rem 0 0;
  }

  .num {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-dark);
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
  }

  .num.done {
    background: var(--accent);
    color: #fff;
  }

  .foot {
    margin-top: 1.4rem;
    text-align: center;
  }

  .foot a {
    color: var(--accent-dark);
    font-weight: 600;
  }
</style>
