<script lang="ts">
// A user as displayed in timeline
    import Userpic from "./userpic.svelte";

    let {username, pfpurl, statusemojie} = $props();
</script>
<div class={(statusemojie != undefined) ? "user active": "user"}>
    <span>{username}</span>
    <Userpic {pfpurl} size={40} {statusemojie} {username}/>
</div>

<style>
    .user {
        display: flex;
        gap: 1em;
        align-items: center;
    }
    
    .active {
        font-weight: bold;
    }
    
</style>