<script lang="ts">
    let { msg }:{msg:string} = $props();
</script>
{#if msg != ""}
    <p>{msg}</p>
{/if}
<style>
    p {
        color:red;
    }
</style>