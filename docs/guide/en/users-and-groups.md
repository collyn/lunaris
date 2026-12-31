# Users, groups and rights

Give each person their own account on your server, and decide with groups which computers they may use. This is done on the server's web page, by an administrator.

## Add a person

1. On the web page, open **Administration**, then **Users**.
2. Press **Add user** (1).

   ![The list of users: 1 add, 2 edit, 3 delete](../images/users-and-groups-users-en.webp)

3. Type a **Username** and a **Password** of at least 10 characters.
4. Choose the **Role**: **User** for most people, **Admin** for someone who also looks after the server.
5. Press **Create User**.

   ![The form for a new user](../images/users-and-groups-add-en.webp)

6. Tell the person the server's address, the name and the password.

A new **User** sees no computers yet. Put them in a group next.

## What each role may do

| Role | May use | May change |
|---|---|---|
| **User** | The computers of their groups | Their own two-step sign-in and sign-ins |
| **Manager** of a group | The computers of that group. They see who is connected to them, from which address, and can end those sessions | Nothing in the settings |
| **Admin** | Every computer | Everything: users, groups, computers, the server |

> **Tip:** Keep a second administrator account. If one password is forgotten, the other administrator can set a new one.

## Decide who may use which computers

A group joins people and computers: everyone in the group may use every computer in it.

1. Open **Administration**, then **Groups**.
2. Press **Add group**, type a name such as "Office", and press **Create Group**.
3. Open the group by pressing its card (1).
4. Tick the people under **Users** (3) and the computers under **Computers** (4).
5. If someone should look after these computers, choose them as **Manager** (2). A manager may use the computers without being ticked.
6. Press **Save Membership** (5).

![A group: 1 its card, 2 manager, 3 users, 4 computers, 5 save](../images/users-and-groups-groups-en.webp)

A person can be in several groups, and a computer too. Someone who is taken out of a group is cut off from its computers, also when they are connected at that moment.

If you delete a group, the people and computers stay, but the people lose the access they had through it.

## Give someone a new password

1. In **Administration**, **Users**, press the pencil next to the person.
2. Type the new password under **Reset Password (leave blank to keep current)** (3).
3. Press **Save Changes**.

![Editing a user: 1 role, 2 status, 3 new password, 4 groups](../images/users-and-groups-edit-en.webp)

The person is signed out everywhere and signs in again with the new password. People cannot change their password themselves: they ask an administrator. An administrator changes their own password in the same place.

## Turn an account off

Use this when someone is away or has left, and you may need the account again.

1. Press the pencil next to the person.
2. Turn off the switch under **Status** (2). It then says **Disabled**.
3. Press **Save Changes**.

Their sessions end at once and they cannot sign in. Turn the switch on again (**Active**) to let them in.

To remove the account for good, press the bin next to it. This cannot be undone.

## When someone lost their phone

An account with two-step sign-in shows a **2FA** badge. If the person has neither the phone nor a recovery code:

1. Make sure it is really them who asks, for example by calling them.
2. Press **Reset 2FA** next to their name and confirm.

They are signed out everywhere and then sign in with the password only. They can turn two-step sign-in on again: see [Your account and two-step sign-in](account-security.md).

## If it does not work

- **There is no Administration on the page.** Your account is not an administrator.
- **Someone sees no computers.** They are in no group, or their group has no computers.
- **You cannot disable or delete your own account, or take away your own administrator role.** Another administrator has to do it. The last active administrator is always kept.
- **For one visit an account is too much.** Send a link instead: [Invite someone with a link](invites.md).
