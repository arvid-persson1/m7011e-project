<script lang="ts">
    import Group from "#lib/components/group.svelte";
    import Header from "#lib/components/header.svelte";
    import { getGroups } from "#lib/fetcher.ts";
</script>
<svelte:head>
    <title>Your Groups | Timetracker</title> 
</svelte:head>
<Header/>
<main>
    <h1>Your Groups</h1>
    <div class="groups">
        {#await getGroups()}
            <p>Loading...</p>
        {:then groups} 
            {#each groups as group}
                <Group groupInfo={group}/>
            {/each}
        {/await}
    </div>
    <button>Create new group</button>
</main>

<style>
    .groups {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
        gap: var(--padding-s);
        margin-bottom: var(--padding-l);
    }
</style>