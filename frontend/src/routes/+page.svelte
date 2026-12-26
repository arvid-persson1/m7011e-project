<script lang="ts">
    import Activity from "#lib/components/activity.svelte";
    import Header from "#lib/components/header.svelte";
    import { Modal, Content, Trigger} from "sv-popup";
    import { getLatestActivities } from "#lib/fetcher.ts";
    import Newactivityform from "../lib/components/newactivityform.svelte";
    import { formatTime } from "#lib/util.ts";
    import { onMount } from "svelte";
    import {authClient} from "#lib/client.ts";
    import { apiCall, Method } from "#lib/api.ts";
    const session = authClient.useSession();
    let doingTask = $state("");
    let time = $state(0);

    $effect(() => {
        if (!doingTask) {
            return; // No activity active -> no timer
        }
        time = 0; // reset, TODO: fetch from api

        const interval = setInterval(() => {
            time += 1;
        }, 1000);

        // Cleanup, remove interval
        return () => {
            clearInterval(interval);
        }
    })

    onMount(() => {
        if (doingTask) {
            setInterval(() => {time+=1;},1000);
        }
    })

    function activityStarted(id:string) {
        doingTask = id;
    }
    
    function stopActivity() {
        apiCall("/stop/"+doingTask,Method.POST).then(() => {
            doingTask = "";
        })
    }
</script>
<svelte:head>
    <title>Timetracker</title> 
</svelte:head>
<Header/>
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
                    <p class="progress">Doing something for {formatTime(time)}.</p>
                    <button onclick={stopActivity} class="redbutton">Stop</button>
                    <!--{#await getTaskInfo(doingTask)}
                        <p class="progress">... for ... minutes</p>
                    {:then taskInfo} 
                        <div class="centercontainer">
                            <div class="pulse" style="background-color: #{taskInfo.color};"></div>
                            <div class="pulse pulse2" style="background-color: #{taskInfo.color};"></div>
                        </div>
                        <p class="progress">{taskInfo.name} for {formatTime(time)}.</p>
                        <button onclick={stopActivity} class="redbutton">Stop {taskInfo.name}</button>
                    {/await}--> <!--Waiting for more endpoints-->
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
        {#await getLatestActivities()}
            <p>Loading...</p>
        {:then activities} 
            <div class="activities">
                {#each activities as activity}
                    <Activity activity = {activity}/>
                {/each}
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