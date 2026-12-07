<script lang="ts">
    import { getGroupInfo, getUserInfo, type UserInfo } from "#lib/fetcher.ts";
    import { onMount } from "svelte";
    import Userpic from "./userpic.svelte";
    import { formatTime } from "#lib/util.ts";
    export type Activity = {
        user: string,
        task_group: string,
        task_name: string,
        task_color: string,
        task_emojie: string,
        start: number,
        end: number|null
    }
    let {activity}:{activity:Activity} = $props();
    let userinfo:UserInfo|undefined = $state();
    let group_name = $state();
    let totalTime = $state(0)

    onMount(async () => {
        totalTime = (activity.end ? activity.end : Math.floor(Date.now()/1000))-activity.start;
        userinfo = await getUserInfo(activity.user); 
        group_name = (await getGroupInfo(activity.task_group)).name;
        
    });

</script>
<div class="activity" style="background-color: #{activity.task_color};">
    <div class="container">
        <span class="user med">{userinfo?.username}</span>
        <span class="group">{group_name}</span>
        <span class="task big">{activity.task_name}</span>
        <div class="profile">
            {#if userinfo}
            <Userpic pfpurl={userinfo.pfp} statusemojie={activity.end == null ? activity.task_emojie : undefined} username={userinfo?.username}/>
            {/if}
        </div>
        <span class="time">{formatTime(totalTime)}</span>
    </div>
</div>

<style>
    .activity {
        padding-left: var(--padding-s);
    }
    .container {
        padding: var(--padding-m);
        background-color: rgba(255, 255, 255, 0.5);
        display: grid;
        grid-template-columns: auto 70px;
        height: 100%;
        box-sizing: border-box;
    }
    .profile {
        grid-column: 2;
        grid-row: 2 / 4;
        justify-self: end;
        transform: translateX(-8px);
    }
    .group {
        text-align: right;
    }
</style>