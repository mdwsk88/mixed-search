# The 80-question test

[中文说明](README.zh-CN.md)

Do search engines asked together find more than the best of them alone, when the AI is given no more results? This is how the scores in the app were measured, with all that is needed to check them.

```bash
python3 bench/bench.py   # prints the tables below from the saved results; nothing to install, nothing is asked
```

## What came out

Six results for each question, whether from one engine or two.

| Asked | Points of 147 | Chinese | English | All | Without news |
| --- | --- | --- | --- | --- | --- |
| Parallel and You.com | 141 | 92 | 99 | 96 | 95 |
| DeepSeek and You.com | 138 | 94 | 94 | 94 | 93 |
| DeepSeek and Parallel | 136 | 92 | 93 | 93 | 92 |
| Parallel | 137 | 91 | 95 | 93 | 92 |
| You.com | 133 | 88 | 93 | 90 | 91 |
| DeepSeek | 116 | 86 | 73 | 79 | 78 |

Either order gives Parallel and You.com the same. Question by question, the pair did better than Parallel alone on 4 and worse on none. Luck alone would do that one time in eight, so **it is promising, not proven**. Against You.com alone it did better on 11 and worse on 3. DeepSeek and Parallel got a point less than Parallel alone.

### Two that are left out

Keenable and Tavily aren't here. Keenable's [terms](https://keenable.ai/terms) don't allow giving benchmark results to third parties, and Tavily's [terms](https://www.tavily.com/terms) don't allow disclosing performance information or analysis to them (both read on January 1, 2027). They will be added once they allow it. If another provider objects, please open an issue.

## How it was done

- **Questions.** 80 with a known answer, 34 in Chinese and 46 in English: documentation, error messages, cloud limits, AI APIs, a few facts and some news. They are in [questions.json](questions.json).
- **Points.** One if a site that should be found, such as the official documentation, is among the six. One more if the answer itself is in their text, for the 67 questions whose answer isn't already in the question. That makes 147. The other columns are out of 100.
- **Mixing.** In turn from each: the first of one, the first of the other, then the second of each. A page both found is kept once.

## What it doesn't show

- **Whether the AI answers better.** It scores what a search finds, not what is made of it.
- **Your kind of question.** I wrote them, and they lean towards software.
- **A steady gap.** Each engine was asked once. Take a difference of a point or two as nothing.
- **One day for all.** DeepSeek and You.com were asked on October 18, 2026, Parallel on December 30. That could favour the later one on news, so the last column leaves out the 10 questions about news and dates.
- **How the app's usual pair does.** Keenable is in it, so it has no score here.
- **Which engine is best.** There are only three here. The others were not measured in full, or may not be published.

After the first run two questions were given one more site each that should count, the same for every engine.

## Try another engine

Save what it answered, best first, as `{"A1": [{"url": "…", "text": "title and excerpt"}], …}`, with the ids in questions.json. Then:

```bash
python3 bench/bench.py grade found.json > bench/results/my-engine.json
```

Add it to `combos` in `bench.py` to see it in the table. The saved results hold no page and no address: only the two marks for each, and a short hash to know a page that two engines found.
