<script lang="ts">
    import Activity from "#lib/components/activity.svelte";
    import { Modal, Content, Trigger} from "sv-popup";
    import { type ActivityInfo } from "#lib/apitypes.ts";
    import Newactivityform from "../lib/components/newactivityform.svelte";
    import { formatTime } from "#lib/util.ts";
    import { onMount } from "svelte";
    import {authClient} from "#lib/client.ts";
    import { apiCall, apiFetch, Method } from "#lib/api.ts";
    import { assertApiAccess } from "#lib/api.ts";
    
    const session = authClient.useSession();
    let latestActivitiesPromise = $state<Promise<Array<ActivityInfo>>|null>(null);
    let doingTask = $state<ActivityInfo | null>(null);
    let time = $state(0);
    let defaultStopTime = $state<string>("");
    let selectedStopTime = $state<string>("");

    $effect(() => {
        if (!doingTask) {
            return; // No activity active -> no timer
        }
        time = Math.floor((Date.now()/1000) - doingTask.start); // reset, TODO: fetch from api

        const interval = setInterval(() => {
            time += 1;
        }, 1000);

        // Cleanup, remove interval
        return () => {
            clearInterval(interval);
        }
    })

    onMount(async () => {
        await assertApiAccess();
        doingTask = await apiFetch("/current");
        latestActivitiesPromise = apiFetch<Array<ActivityInfo>>("/latest");
    })

    async function activityStarted(id:string) {
        doingTask = await apiFetch("/current");
        if (doingTask) {
            doingTask.start = Date.now()/1000; // This to ensure atleast initial sync.
        }
    }

    function stopActivity(time:string|undefined=undefined) {
        if (!doingTask) {
            return;
        }
        const callback = () => {
            doingTask = null;
        } 
        if (time && time != defaultStopTime) {
            const timestamp = Math.floor(new Date(time).getTime()/1000);
            apiCall("/stop?since="+timestamp,Method.POST).then(callback)
        } else {
            apiCall("/stop",Method.POST).then(callback)
        }
        latestActivitiesPromise = apiFetch<Array<ActivityInfo>>("/latest"); // Update the activity list
    }

    function stopSubmit(e:SubmitEvent) {
        e.preventDefault();
        stopActivity(selectedStopTime);
    }

    function stopDialogueOpen() {
        defaultStopTime = new Date().toLocaleString();
        selectedStopTime = defaultStopTime;
    }
</script>
<svelte:head>
    <title>Timetracker</title> 
</svelte:head>
<main>
    {#if $session.data}
        {#if doingTask}
            <div class="hero">
                <h1>Keep it up!</h1>
                <div class="progress-container">
                    <div class="centercontainer">
                        <div class="pulse" style="background-color: #ee8888;"></div>
                        <div class="pulse pulse2" style="background-color: #ee8888;"></div>
                    </div>
                    
                    <div class="centercontainer">
                        <div class="pulse" style="background-color: #{doingTask.task.color};"></div>
                        <div class="pulse pulse2" style="background-color: #{doingTask.task.color};"></div>
                    </div>
                    <p class="progress">{doingTask.task.name} for {formatTime(time)}.</p>
                    
                    <Modal basic button={false}>
                        <Content>
                            <form action="" onsubmit={stopSubmit} class="stopform">
                                <h2>When did you stop?</h2>
                                <span>(Defaulting to the current time)</span>
                                <input
                                type="datetime-local"
                                name="stoptime"
                                id="stoptime"
                                bind:value={selectedStopTime}
                                min={new Date(doingTask.start*1000).toLocaleString()}
                                max={defaultStopTime}
                                step=1
                                >
                                <p>{doingTask.task.name} for {
                                formatTime(Math.floor(new Date(selectedStopTime).getTime()/1000)-doingTask.start)
                                }.</p>
                                <button class="redbutton">Stop</button>
                            </form>
                        </Content>
                        <Trigger>
                            <button class="redbutton" onclick={stopDialogueOpen}>Stop {doingTask.task.name}</button>
                        </Trigger>
                    </Modal>
                    
                </div>
                
            </div>
        {:else}
            <div class="hero">
                <h1>What are you up to, {$session.data.user.name}?</h1>
                <Modal basic button={false}>
                    <Content>
                        <Newactivityform startCallback={activityStarted}/>
                    </Content>
                    <Trigger>
                        <button class="start">Start activity</button>
                    </Trigger>
                </Modal>
            </div>
        {/if}
        <h2>Latest activity</h2>
        {#await latestActivitiesPromise}
            <p>Loading...</p>
        {:then activities} 
            <div class="activities">
                {#each activities as activity}
                    <Activity activity = {activity}/>
                {/each}
                {#if !activities || activities.length == 0}
                    No recent activities to show
                {/if}
            </div>
        {/await}
    {:else}
        <div class="hero">
            <h1>Welcome to Timetracker!</h1>
            <p>Please sign in to continue</p>
            <button
                onclick={async () => {
                    await authClient.signIn.social({
                        provider: "keycloak",
                    })
                }}
            >
                Sign in    
            </button>

        </div>
    {/if}
    
    
</main>

<style>
    .activities {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(350px, 1fr));
        gap: var(--padding-s);
    }

    h1 {
        font-size: 4rem;
        margin-top: 0;
    }

    .hero {
        margin-block: 4rem;
        text-align: center;
    }

    .hero > p {
        font-size: larger;
    }

    .start {
        font-size: 2rem;
        width: 300px;
    }
    .progress {
        font-size: 1.8rem;
    }
    .progress-container {
        margin-inline: auto;
        position: relative;
    }
    .centercontainer {
        position: absolute;
        top: 50%;
        left: 50%;
        transform: translate(-50%,-50%);
        z-index: -2;
    }
    .pulse {
        position: absolute;
        top: 50%;
        left: 50%;
        width: 600px;
        height: 600px;
        border-radius: 50%;
        animation: pulse 6s ease-in-out infinite;
        opacity: 0.4;
    }
    .pulse2 {
        width: 400px;
        height: 400px;
        animation: pulse 5s ease-in-out infinite;

    }
    .stopform {
        display: flex;
        flex-direction: column;
        align-items: center;
    }

    .stopform > button {
        margin-top: var(--padding-m);
        margin-bottom: var(--padding-l);
    }

    @keyframes pulse {
        0% {
            transform: translate(-50%,-50%) scale(90%);
        }
        50% {
            transform: translate(-50%,-50%) scale(110%);
        }
        100% {
            transform: translate(-50%,-50%) scale(90%);
        }
    }
</style>