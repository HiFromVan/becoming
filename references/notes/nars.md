# NARS（非公理推理系统）

Pei Wang（Temple 大学）从 1980 年代末开始的通用人工智能项目。代码：https://github.com/opennars
（Java 版 OpenNARS；C 写的实用版 ONA，由 Patrick Hammer 主导；NARS-GPT 把大模型当语言接口。）

## 理论核心
- **智能的定义（AIKR）**：在知识和资源都不够的情况下适应环境的能力。系统有限、要实时响应、对新任务开放。
- **非公理逻辑（NAL）**：词项逻辑，推理规则有演绎、归纳、溯因、修正。归纳和溯因是"弱"推理，靠不断累积证据变强。
- **真值 = (频率, 置信度)**：频率是正面证据的比例，置信度是"现有证据占将来全部证据的比例"。没有绝对真，只有基于证据的信念。
- **经验语义**：一句话的真假、一个词的意思，只由系统自己的经验决定，不依赖外部模型。
- **注意力 = 预算**：概念、任务、信念各带优先级，放在"袋子"里按概率挑选，优先级低的会被遗忘。没有固定算法，每个问题的解法由当时的资源分配决定。

## 关于自我和意识
- **自我**：系统里有一个保留词 SELF，最初的含义是"我就是我能做的和能感觉到的一切"，之后靠经验长出来。自我认识永远不完整、可修正，"不一定收敛到真正的自己"。
- **自我觉察**：把自己的推理过程当作输入，系统能回答"我现在在想什么"。
- **自我控制**：在自动推理之上加一层"心理操作"：给自己生成任务、怀疑自己的信念、把注意力放到某个概念上。
- **意识**：意识 = 自我觉察 + 自我控制（2020 年论文）。作者认为 NARS 的设计"使系统能有意识"，"困难问题"只是第一人称与第三人称两种经验之间的差距。**这是论证，没有实验检验。**
- **目标从哪来**：设计者和用户给的任务，加上推导出来的子目标。唯一接近"内在动机"的是追求满足感（pleasure-seeking）。**没有自我维持或生存的驱动。**

## 实际做到的
- 自我相关的功能只在手写的小例子上跑过（"仍处在早期"，"初步实现"）。
- ONA 在 Pong、Space Invaders、网格机器人上和表格 Q-learning 比过数据效率；2024 年有独立研究用它做操作性条件学习。
- 都是小规模演示，没有大规模能力的证据。

## 和石堆 01 的关系
- **对立的立场**：NARS 说意识的核心是"知道自己、控制自己"（高阶理论一派）；石堆 01 说自主的核心是"必须靠自己维持自己的存在"（自创生一派）。
- **天然的反例候选**：NARS 有自我觉察和自我控制，但没有自我维持。如果它表现出自主，石堆 01 的"必要性"就被推翻。
- **可以借的**：AIKR 的"资源不够"和我们实验里的"能量"很像，区别在于 NARS 的资源不够只会让它想得慢，不会让它消失。

## 来源
- Wang, Li, Hammer, *Self in NARS, an AGI System*, Frontiers in Robotics and AI, 2018. https://www.frontiersin.org/journals/robotics-and-ai/articles/10.3389/frobt.2018.00020/full
- Pei Wang 论文列表：https://cis.temple.edu/~pwang/papers.html
- Hammer, *Reasoning-Learning Systems Based on Non-Axiomatic Reasoning System Theory*, 2022. https://proceedings.mlr.press/v192/hammer22a.html
- Johansson, ONA 操作性条件学习研究, Frontiers in Robotics and AI, 2024. https://www.frontiersin.org/journals/robotics-and-ai/articles/10.3389/frobt.2024.1440631/pdf
