<script lang="ts">
    // Component to show a username + pfp, with optional status emojie
    import Profilepic from "./profilepic.svelte";

    let {pfpurl, size = 50, username, statusemojie}:{pfpurl: string, size?:number, statusemojie?:string, username:string} = $props();
</script>

<div class="pfp-container">
    <Profilepic imageurl={pfpurl} name={username} {size} />
    <div class="border" class:active={statusemojie != null} style="width: {size}px; height: {size}px;"></div>
    {#if statusemojie}
        <span class="status">{statusemojie}</span>
    {/if}
</div>

<style>
    .pfp-container {
        position: relative;
        width: fit-content;
    }
    .status {
        position: absolute;
        bottom: 0;
        right: 0;
        transform: translate(13px, 5px);
        font-size: 1.5em;
    }
    .border {
        top: 0;
        left: 0;
        border-radius: 50%;
        position: absolute;
        box-sizing: border-box;
    }
    .active {
        border: 3px solid rgb(0, 177, 19);
    }
</style>