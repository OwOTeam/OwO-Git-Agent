use super::{NewTask, Permission, fixture, new};

#[tokio::test]
async fn a_plan_rejects_push_and_worktree_before_anything_starts() {
    let all = fixture().await;
    for (push, tree) in [(true, false), (false, true), (true, true)] {
        let task = NewTask {
            permission: Permission::Plan,
            push,
            tree,
            ..new("plan")
        };
        let error = all.workspace.begin_task(&all.id, task).await.unwrap_err();
        assert_eq!(error.code, "bad_request");
        assert_eq!(all.workspace.tasks(&all.id).unwrap().len(), 0);
    }
}
