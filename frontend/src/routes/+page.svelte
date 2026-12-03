<script lang="ts">
    import Timeline from "#lib/components/timeline.svelte";
/*
type Activity = {
        task_color: String,
        task_emojie: String,
        start: number,
        end: number,
    } 
*/
</script>
<h1>Timeline</h1>
<Timeline timelines={{
"ea65": [
    {task_name: "Study", task_color: "ffdd11",task_emojie: "📖", start: 1796207000, end: 1796220000},
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796223600, end: 1796238600},
],
"f105":[
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796193600, end: 1796213600},
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796284000, end: null},
],
"53ba": [
    {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: 1796225000, end: 1796230000},
    {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: 1796279000, end: 1796285000},
]
}}
memberData={[
    {user_id: "ea65", username: "James", pfp: "/testpfp/person.png", role: ""},
    {user_id: "f105", username: "Miranda", pfp: "/testpfp/person2.png", role: ""},
    {user_id: "53ba", username: "Leif", pfp: "/testpfp/person3.png", role: ""},
]}
/>
