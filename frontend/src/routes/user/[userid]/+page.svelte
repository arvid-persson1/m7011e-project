<script lang="ts">
    import Timeline from '#lib/components/timeline.svelte';
    import User from '#lib/components/user.svelte';
    import type { MemberTable } from '../../group/[groupid]/+page.server.js';

    let {data} = $props();
    let memberTable = $derived.by(getMemberTable)
    function getMemberTable() {
        const table:MemberTable = {};
        table[data.userID] = {
            user_id: data.userID,
            username: data.userData.username,
            pfp_url: data.userData.pfp,
            role: "Member",
        };
        return table;
    }

</script>
<main>
    <User username={data.userData.username} pfpurl={data.userData.pfp} vertical></User>
    <Timeline endpoint={{userID:data.userID}} from={Date.now()/1000 - 3600*24} to={Date.now()/1000+3600} members={memberTable} />
</main>
<style>
    main {
        margin-top: var(--padding-l);
    }
</style>