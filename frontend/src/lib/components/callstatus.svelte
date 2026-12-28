<script lang="ts">
    import type { Snippet } from "svelte";
    import Errormsg from "./errormsg.svelte";

    let {
            promise,
            successMessage,
            loadingMessage,
            content
        }: {
            promise:Promise<any>|undefined|null,
            successMessage:string,
            loadingMessage:string,
            content:Snippet | null
        } = $props();
</script>

{#if promise}
    {#await promise}
        <p>{loadingMessage}</p>
    {:then result} 
        <p style="color:#118800;">{successMessage}</p>
    {:catch error}
        <Errormsg msg={error}></Errormsg>
    {/await}
{:else if content}
    {@render content()}
{/if}