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
  <p class="muted">Loading…</p>
{:else}
  <div class="welcome">
    <p class="eyebrow">Photo Coverage</p>
    <h1>Know who you still need photos of.</h1>
    <p class="lead">
      Every activity keeps its own roster and a manual photo count per student,
      so gaps are easy to spot. Photos themselves stay wherever they already
      live on your Mac.
    </p>

    {#if error}
      <p class="banner-error">{error}</p>
    {/if}

    <div class="steps">
      <div class="card step">
        <span class="num">1</span>
        <div>
          <h2>Add your students</h2>
          <p class="muted">
            {studentCount > 0
              ? `${studentCount} ${studentCount === 1 ? "student" : "students"} ready.`
              : "Names and an optional picture. You can add more later."}
          </p>
        </div>
        <button class="btn" type="button" onclick={() => (studentOpen = true)}>
          Add student
        </button>
      </div>

      <div class="card step">
        <span class="num">2</span>
        <div>
          <h2>Create an activity</h2>
          <p class="muted">
            It starts with every active student on the roster; remove whoever
            wasn't there.
          </p>
        </div>
        <button
          class="btn primary"
          type="button"
          onclick={() => (activityOpen = true)}
        >
          New activity
        </button>
      </div>
    </div>

    <p class="muted foot">
      Looking for something? <a href="/activities">Browse activities</a> or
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

  .eyebrow {
    text-transform: uppercase;
    letter-spacing: 0.12em;
    font-size: 0.72rem;
    font-weight: 700;
    color: var(--accent);
    margin: 0 0 0.4rem;
  }

  .lead {
    color: var(--muted);
    font-size: 1.02rem;
    margin: 0.4rem 0 1.6rem;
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

  .foot {
    margin-top: 1.4rem;
    text-align: center;
  }

  .foot a {
    color: var(--accent-dark);
    font-weight: 600;
  }
</style>
