<script lang="ts">
    import { getGroupInfo, getUserInfo, type TaskInfo, type UserInfo } from "#lib/fetcher.ts";
    import { onMount } from "svelte";
    import Userpic from "./userpic.svelte";
    import { formatTime } from "#lib/util.ts";
    export type Activity = {
        user_id: string,
        task: TaskInfo,
        start: number,
        end: number|null
    }
    let {activity}:{activity:Activity} = $props();
    let userinfo:UserInfo|undefined = $state();
    let group_name = $state();
    let time = $state(0);
    let additionalTime = $state(0);
    let totalTime = $derived(time + additionalTime);

    onMount(async () => {
        time = Math.floor((activity.end ? activity.end : (Date.now()/1000))-activity.start);
        userinfo = await getUserInfo(activity.user_id); 
        group_name = (await getGroupInfo(activity.task.group_id)).name;
        if (activity.end === null) {
            setInterval(() => {
                additionalTime++;
            }, 1000);
        }
    });

</script>
<div class="activity" style="background-color: #{activity.task.color};">
    <span class="background-emoji">{activity.task.emoji}</span>
    <div class="container">
        <span class="user med">{userinfo?.username}</span>
        <span class="group">{group_name}</span>
        <span class="task big">{activity.task.name}</span>
        <div class="profile">
            {#if userinfo}
            <Userpic pfpurl={userinfo.pfp} statusemojie={activity.end == null ? activity.task.emoji : undefined} username={userinfo?.username} size={60}/>
            {/if}
        </div>
        <span class="time">{formatTime(totalTime)}</span>
    </div>
</div>

<style>
    .activity {
        padding-left: var(--padding-s);
        position: relative;
        z-index: -2;
        overflow: hidden;
    }
    .container {
        padding: var(--padding-m);
        background-color: rgba(255, 255, 255, 0.5);
        display: grid;
        grid-template-columns: auto auto 70px;
        height: 100%;
        box-sizing: border-box;
        z-index: 5;
    }
    .background-emoji {
        position: absolute;
        font-size: 14rem;
        right: 30%;
        top: 40%;
        transform: translate(50%, -50%);
        opacity: 0.3;
        z-index: -1;
    }
    .profile {
        grid-column: 3;
        grid-row: 2 / 4;
        justify-self: end;
        transform: translateX(-8px);
    }
    .group {
        text-align: right;
        grid-column: 2/4;
    }
    .time {
        grid-row: 3;
    }
</style>