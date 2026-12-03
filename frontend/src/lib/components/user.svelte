<script lang="ts">
    let {username, pfpurl, statusemojie} = $props();
</script>
<div class={(statusemojie != undefined) ? "user active": "user"}>
    <span>{username}</span>
    <div class="pfp-container">
        <img src="{pfpurl}" alt="{username}'s profile picture" height="40">
        {#if statusemojie}
            <span class="status">{statusemojie}</span>
        {/if}
    </div>
</div>

<style>
    .user {
        display: flex;
        gap: 1em;
        align-items: center;
    }
    .active img {
        border: 3px solid rgb(0, 177, 19);
    }
    .active {
        font-weight: bold;
    }
    img {
        border-radius: 50%;
        width: 40px;
        height: 40px;
        object-fit: cover;
        box-sizing: border-box;
    }
    .pfp-container {
        position: relative;
    }
    .status {
        position: absolute;
        bottom: 0;
        right: 0;
        transform: translate(13px, 5px);
        font-size: 1.5em;
    }
</style>