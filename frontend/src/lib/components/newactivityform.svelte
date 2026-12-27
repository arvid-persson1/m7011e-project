<script lang="ts">
    import { apiCall, Method } from "#lib/api.ts";
    import { getGroupInfo, getTasks } from "#lib/fetcher.ts";
    let {startCallback = $bindable() } = $props();

    function startActivity(taskID:string) {
        apiCall("/start/"+taskID,Method.POST).then(() => {
            startCallback(taskID);
        })
    }

</script>
<div class="activityform">
    <h2>New activity</h2>
    {#await getTasks()}
        <p>Loading...</p>
    {:then tasks}
        <p>Pick an activity to start</p> 
        <div class="tasklist">
            {#each tasks as task}
                <button class="task" onclick={startActivity.bind(window,task.id)}>
                    <div class="contents">
                        <span class="name">{task.name}</span>
                        {#await getGroupInfo(task.group_id)}
                            <span>...</span>
                        {:then groupInfo}
                            <span>{groupInfo.name}</span> 
                        {/await}
                    </div>
                </button>
            {/each}

        </div>
    {/await}
</div>

<style>
    .tasklist {
        display: flex;
        flex-wrap: wrap;
        gap: var(--padding-m);
    }
    .name {
        font-family: "Suez one", "sans";
        margin-right: 1rem;
    }

</style>