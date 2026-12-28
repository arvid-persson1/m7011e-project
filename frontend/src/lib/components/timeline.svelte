<script lang="ts">
    // This component takes in a from and to timestamp, alongside member user info,
    // and fetches and displays the timeline

    import { onMount } from "svelte";
    import User from "./user.svelte";
    import { getGroupTimeline, getUserInfo, type TimelineInfo, type UserInfo } from "#lib/fetcher.ts";
    import {Modal, Trigger, Content} from "sv-popup";
    import type { MemberTable } from "../../routes/group/[groupid]/+page.server";


    let {groupID, from, to, members} : {groupID:string, from:number, to:number, members:MemberTable} = $props()

    let totalTime:number = $derived(to-from);
    let now:number = $state(0);

    function getUserStatus(timelineData:TimelineInfo, id:string) {
        if (!(id in timelineData)) {
            throw Error("User not found");
        }
        for(let activity of timelineData[id]) {
            if (activity.end == null) {
                return activity.task.emoji;
            }
        }
        return undefined;
    }

    function getNow() {
        //return 1796240000;
        return Date.now()/1000;
    }

    function show_period(start:number,end:number) {
        from = start;
        now = getNow();
        to = end;
        
    }

    function getTimePercentage(time:number) {
        return (time-from)/totalTime * 100;
    }

    function clamp100(n:number) {
        return Math.min(Math.max(n,0),100);
    }

    function getDayTimes() {
        let end = new Date(to*1000);
        // Round down to nearest hour
        end.setMinutes(0);
        end.setSeconds(0);
        end.setHours(0);
        let dayTime = end.getTime()/1000; // Timestamp of this day
        let times = [];
        let day = end.toDateString()
        while (getTimePercentage(dayTime) >= 0) {
            times.push({"day": day, "time":dayTime});
            let yesterday = new Date((dayTime-3600*24)*1000); // TODO handle summertime
            dayTime = yesterday.getTime()/1000;
            day = yesterday.toDateString();
        }
        return times;
    }

    function getTickTimes() {
        let end = new Date(to*1000);
        // Round down to nearest hour
        end.setMinutes(0);
        end.setSeconds(0);
        let hourTime = end.getTime()/1000; // Timestamp of this hour
        let times = [];
        let hour = end.getHours()
        while (getTimePercentage(hourTime) >= 0) {
            times.push({"hour": hour, "time":hourTime});
            hourTime -= 3600 // Count down one hour at a time
            hour = (hour-1 + 24) % 24;
        }
        return times;
    }

    function toDateString(timestamp:number) {
        return new Date(timestamp*1000).toISOString();
    }

    function addEmptyUsers(timeline:TimelineInfo) {
        // Add an empty activity list to users
        // whose id is not in time line so they
        // will still be shown
        for (let userid in members) {
            if (!(userid in timeline)) {
                timeline[userid] = [];
            }
        }
        return timeline;
    }

    onMount(()=>{
        show_period(from,to);
    })

</script>

<div class="timeline">
    <div class="gridcontainer">

        <div></div>
        <div class="nowcontainer">
            {#each getDayTimes() as time}
                <div class="day" style="left: {getTimePercentage(time.time)}%">
                <span>{time.day}</span>
                <div class="vline"></div>
            </div>
            {/each}
            <div class="now" style="left: {getTimePercentage(now)}%">
                <span>Now</span>
                <div class="vline"></div>
            </div>
        </div>
        <div class="timelabel">Time</div>
        <div class="ticks">
            {#each getTickTimes() as time}
                <div class="tick" style="left: {getTimePercentage(time.time)}%">
                    <span>
                        <span>{String(time.hour).padStart(2,'0')}</span><span class="minute">:00</span>
                    </span>
                    <div class="vline"></div>
                </div>
            {/each}
        </div>
        {#await getGroupTimeline(groupID)}
            <p>Loading...</p>
        {:then timelineData} 
            {#each Object.entries(addEmptyUsers(timelineData)) as entry}
                {@const user = members[entry[0]]}
                <div class="user">
                    <User username={user.username} pfpurl={user.pfp_url} statusemojie={getUserStatus(timelineData,entry[0])}/>
                </div>
                <div class="linecontainer">
                    {#each entry[1] as activity}
                        <Modal basic>
                            <Content>
                                <h2>{activity.task.emoji} {activity.task.name}</h2>
                                <p>{user.username} did this from {toDateString(activity.start)} to {activity.end ? toDateString(activity.end) : "now"}</p>
                            </Content>
                            <Trigger>
                                <div class="activity" style="left: {clamp100(getTimePercentage(activity.start))}%; background-color: #{activity.task.color}; width: {((activity.end ? activity.end : now) - Math.max(activity.start,from))/totalTime * 100}%;" title="{activity.task.name}">
                                    <span class="taskemojie">{activity.task.emoji}</span>
                                </div>
                            </Trigger>
                        </Modal>
                    {/each}
                    <div class="line"></div>
                </div>
            {/each}
        {/await}
    </div>
</div>

<style>
    .timeline {
        border: 1px solid var(--lightgray);
        background-color: white;
        padding: 1em;
    }
    .gridcontainer{
        display: grid;
        grid-template-columns: auto 1fr;
        grid-template-rows: auto;
        gap: 1em;
        overflow: hidden;
    }
    .timelabel {
        text-align: right;
        color: var(--darkgray);
    }
    .user {
        display: flex;
        flex-direction: row-reverse;
        font-size: large;
    }
    .activity, .tick {
        position: absolute;
        top: 0;
        height: 100%;
    }

    .activity {
        border-radius: 5px;
        z-index: 1;
        overflow: hidden;
    }

    .nowcontainer {
        height: 1em;
    }

    .taskemojie {
        font-size: 2em;
        position: absolute;
        top: 50%;
        left: 0px;
        transform: translateY(-50%);
        user-select: none;
    }

    .linecontainer, .ticks, .nowcontainer {
        position: relative;
        flex-grow: 1;
    }

    .ticks {
        margin-bottom: 1em;
        color: var(--darkgray);
    }

    .vline {
        position: absolute;
        top: 1.5em;
        left: 0px;
        height: 300px;
        width: 1px;
        background-color: rgba(128, 128, 128, 0.2);
    }

    .now {
        transform: translateX(-50%);
        background-color: rgb(187, 0, 19);
        z-index: 4;
    }
    .day, .now {
        position: absolute;
        top: 0px;
        left: 0px;
        z-index: 2;
        color: white;
        padding: 5px;
        border-radius: 5px;
        width: max-content;
    }
    .day {
        background-color: var(--lightgray);
        color: var(--darkgray);
        border-top-left-radius: 0;
        border-bottom-left-radius: 0;
    }
    .now > .vline {
        left: calc(50% - 1px);
        background-color: rgb(187, 0, 19);
        width: 2px;
    }
    .day > .vline {
        left: -1px;
        top: 55px;
        z-index: -2;
        background-color: var(--gray);
        width: 2px;
    }

    .now > span {
        transform: translateX(-50%);
    }

    .tick > span {
        transform: translateX(-50%); /*Make it centered on the axis*/
        display: inline-block;
    }

    .line {
        position: absolute;
        top: calc(50% - 2px);
        left:0;
        background-color: rgb(214, 214, 214);
        height: 4px;
        width: 100%;
    }

    .now {
        position: absolute;
        
    }

    @media screen and (max-width: 1200px) {
        .minute {
            display: none;
        }
    }
    
</style>