
<script lang="ts">
    /*General circle image class with letter fallback. Used both by users and groups*/
    let {name, imageurl, size = 50}:{name: string, size?:number, imageurl?:string} = $props();

    function getNameInitials() {
        let initials = "";
        for(let word of name.split(" ")) {
            initials += word.charAt(0);
        }
        return initials;
    }
</script>

<div class="image-container" style="width: {size}px; height: {size}px;">
    {#if imageurl}
        <img src="{imageurl}" alt="" height="{size}">
    {:else}
        <span style="font-size: {size*0.7}px;">{getNameInitials()}</span>
    {/if}
</div>

<style>

    img {
        border-radius: 50%;
        aspect-ratio: 1;
        object-fit: cover;
        box-sizing: border-box;
    }
    .image-container {
        border-radius: 50%;
        background-color: var(--accent-strong);
        color: white;
        font-family: "Suez One", "Sans";
        display: flex;
        justify-content: center;
        align-items: center;
        overflow: hidden;
    }
</style>