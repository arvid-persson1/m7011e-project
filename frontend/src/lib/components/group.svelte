<script lang="ts">
    // A group as seen in the group list
        import type { GroupInfo } from "#lib/apitypes.ts";
    import Profilepic from "./profilepic.svelte";

    let {groupInfo}: {groupInfo:GroupInfo} = $props()
    
    
</script>
<a href="/group/{groupInfo.id}">
    <div class="group">
        <Profilepic imageurl={groupInfo.image} name={groupInfo.name} size={100}/>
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
    
    .name {
        font-size: larger;
    }
</style>