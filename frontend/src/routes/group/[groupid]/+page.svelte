<script lang="ts">
    import Header from "#lib/components/header.svelte";
    import Timeline from "#lib/components/timeline.svelte";
    let { data } = $props();
</script>
<Header/>
<main>
<h1>{data.groupInfo.name}</h1>
<h2>Timeline</h2>
<Timeline timelines={{
"ea65": [
    {task_name: "Study", task_color: "ffdd11",task_emojie: "📖", start: 1796307000, end: 1796320000},
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796323600, end: 1796338600},
],
"f105":[
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796293600, end: 1796313600},
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796364000, end: null},
],
"53ba": [
    {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: 1796325000, end: 1796330000},
    {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: 1796379000, end: 1796385000},
]
}}
memberData={[
    {user_id: "ea65", username: "James", pfp: "/testpfp/person.png", role: ""},
    {user_id: "f105", username: "Miranda", pfp: "/testpfp/person2.png", role: ""},
    {user_id: "53ba", username: "Leif", pfp: "/testpfp/person3.png", role: ""},
]}
/>
</main>
