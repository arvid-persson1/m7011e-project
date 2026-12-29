import { apiFetch } from "./api";
import type { UserInfo, GroupInfo, TaskInfo } from "./apitypes";

// This files should be mostly seen as legacy code from when there were dummy values
// Components should use the apiFetch method in api.ts directly

const testUserData:{[key: string]: UserInfo} = {
    "ea65": {username: "James", pfp: "/testpfp/person.png"},
    "f105": {username: "Miranda", pfp: "/testpfp/person2.png"},
    "53ba": {username: "Leif", pfp: "/testpfp/person3.png"},
}

const testGroupData:{[key: string]: GroupInfo} = {
    "91a2": {name: "Friends", image: "", id: "91a2"},
    "2163": {name: "LoL Fans", image: "", id: "2163"},
}

const testTaskData:{[key: string]: TaskInfo} = {
    "a412": {id: "a412", name:"Gaming", color:"88ddff", emoji:"🕹️", group_id:"91a2"},
    "e17b": {id: "e17b", name:"Baking", color:"aaeebb", emoji:"🍪", group_id:"91a2"},
    "5d0c": {id: "5d0c", name:"Study", color:"ffdd11", emoji:"📖", group_id:"91a2"},
    "fa42": {id: "fa42", name:"League", color:"dd88ff", emoji:"🕹️", group_id:"2163"},
}

export async function getUserInfo(uuid:string) {
    return apiFetch("/user/"+uuid) as Promise<UserInfo>;
}

export async function getGroupInfo(uuid:string) {
    return apiFetch<{name: string,image: string}>("/group/"+uuid);
}

export async function getTasks(): Promise<Array<TaskInfo>> {
    return apiFetch("/tasks")
}

function createDummyTimeline() {
    let dayStamp = new Date();
    dayStamp.setMinutes(0);
    dayStamp.setSeconds(0);
    dayStamp.setMilliseconds(0);
    let baseTime = dayStamp.getTime()/1000; // Used to make the dummy data always be based around current hour
    return {
        "ea65": [
            {task: testTaskData["5d0c"], start: baseTime-15.3*3600, end: baseTime-13*3600},
            {task: testTaskData["a412"], start: baseTime-21.7*3600, end: baseTime-20*3600},
        ],
        "f105":[
            {task: testTaskData["a412"], start: baseTime-5.3*3600, end: baseTime-2*3600},
            {task: testTaskData["a412"], start: baseTime-1*3600, end: null},
        ],
        "53ba": [
            {task: testTaskData["e17b"], start:  baseTime-1.3*3600, end:  baseTime-0.3*3600},
            {task: testTaskData["e17b"], start: baseTime-11.3*3600, end: baseTime-8.1*3600},
        ]
    }
}