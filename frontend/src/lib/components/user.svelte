<script lang="ts">
// A user as displayed in timeline
    import Userpic from "./userpic.svelte";

    let {username, pfpurl, statusemojie, vertical}:{username:string, pfpurl:string, statusemojie?:string, vertical?:boolean} = $props();
</script>
<div class={(statusemojie != undefined) ? "user active": "user"} class:vertical={vertical}>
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

    .vertical {
        flex-direction: column-reverse;
        justify-content: center;
        gap: 0;
    }
    
</style>