<script lang="ts">
    import type { GroupInfo } from "#lib/fetcher.ts";

    let {groupInfo}: {groupInfo:GroupInfo} = $props()

    function getNameInitials() {
        let initials = "";
        for(let word of groupInfo.name.split(" ")) {
            initials += word.charAt(0);
        }
        return initials;
    }
    
</script>
<a href="/group/{groupInfo.id}">
    <div class="group">
        <div class="image-container">
            {#if groupInfo.image}
                <img src="/img/default_group.png" alt="">
            {:else}
                <span>{getNameInitials()}</span>
            {/if}

        </div>
        <span class="name">{groupInfo.name}</span>
    </div>
</a>

<style>
    .group {
        display: flex;
        flex-direction: column;
        align-items: center;
    }
    a {
        color: black;
        text-decoration: none;
    }
    .image-container {
        border-radius: 50%;
        width: 100px;
        height: 100px;
        font-size: 4em;
        background-color: var(--accent-strong);
        color: white;
        font-family: "Suez One", "Sans";
        display: flex;
        justify-content: center;
        align-items: center;
        overflow: hidden;
    }
    .name {
        font-size: larger;
    }
</style>